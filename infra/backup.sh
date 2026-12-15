#!/bin/sh
set -eu
umask 077
# Work is tmpfs. The archive volume only ever receives authenticated ciphertext.
work=/work
out=/backups
cd "$out"
file="aidflow-$(date -u +%Y%m%dT%H%M%SZ).dump.age"
trap 'rm -f "$work/aidflow.dump" "$work/toc" "$file.partial" "$file.sha256.partial"' EXIT
test ! -e "$file"
test -s /recipient/public.txt
pg_dump -Fc --no-owner --no-acl --lock-wait-timeout=15s --file="$work/aidflow.dump" \
  --exclude-table-data=public.operations \
  --exclude-table-data=public.aidflow_sessions \
  --exclude-table-data=public.aidflow_gps \
  --exclude-table-data=public.aidflow_fixes \
  --exclude-table-data=public.aidflow_sources \
  --exclude-table-data=public.aidflow_feeds \
  --exclude-table-data=public.aidflow_road
unset PGPASSWORD
pg_restore --list "$work/aidflow.dump" >"$work/toc"
for table in aidflow_users aidflow_actions aidflow_ops aidflow_auth_audit migrations; do
  grep -q " TABLE DATA public $table " "$work/toc"
done
if grep -Eq ' TABLE DATA public (operations|aidflow_(sessions|gps|fixes|sources|feeds|road)) ' "$work/toc"; then
  exit 1
fi
# Traverse all archive blocks, including the compressed table data.
pg_restore --file=/dev/null --no-owner --no-acl "$work/aidflow.dump"
age -R /recipient/public.txt -o "$file.partial" "$work/aidflow.dump"
test -s "$file.partial"
mv "$file.partial" "$file"
sha256sum "$file" >"$file.sha256.partial"
sha256sum -c "$file.sha256.partial"
mv "$file.sha256.partial" "$file.sha256"
# Retire only named, completed snapshots, and only after successfully sealing a new one.
# Limit to 28 archives or 1 GiB, preserving at least the two most recent.
count=0
used=0
for sum in $(printf '%s\n' aidflow-????????T??????Z.dump.age.sha256 | sort -r); do
  item="${sum%.sha256}"
  test -f "$item" && test -f "$sum" || continue
  count=$((count + 1))
  used=$((used + $(wc -c <"$item")))
  if [ "$count" -gt 28 ] || { [ "$count" -gt 2 ] && [ "$used" -gt 1073741824 ]; }; then
    rm -f -- "$sum" "$item"
  fi
done
echo "Archive sealed. Restore validation requires the off-cluster identity."
