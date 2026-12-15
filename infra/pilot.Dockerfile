FROM docker.io/library/nginx:stable-alpine@sha256:83cc137be6094da4a311e2882a048eb15d463ff06250f4c05dd611d27468bdce
COPY nginx.conf /etc/nginx/nginx.conf
COPY dist/ /srv/aidflow/
USER 10001:10001
EXPOSE 8080
ENTRYPOINT ["nginx","-g","daemon off;"]
