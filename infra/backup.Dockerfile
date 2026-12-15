FROM docker.io/library/postgres@sha256:69bacad2d537e24ac7f3e54cf875c3f0c2e8a985a40db3f63d27ab777748cd67
COPY --chmod=0555 age /usr/local/bin/age
COPY --chmod=0555 backup.sh /usr/local/bin/aidflow-backup
USER 70:70
ENTRYPOINT ["/usr/local/bin/aidflow-backup"]
