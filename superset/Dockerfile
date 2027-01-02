# L'outil où l'on crée des rapports, réglé pour le CRM. Voir « Superset » dans le README.
FROM python:3.11-slim-trixie
COPY requirements.txt /app/
# Les versions exactes de l'essai : aucune ne change sans qu'on l'ait voulu.
RUN pip install --no-cache-dir --no-compile --requirement /app/requirements.txt
COPY crm.py superset_config.py start.sh /app/
RUN install -d -o nobody -g nogroup -m 700 /var/lib/superset
USER nobody
WORKDIR /app
ENV PYTHONPATH=/app PYTHONDONTWRITEBYTECODE=1 SUPERSET_CONFIG_PATH=/app/superset_config.py \
    SUPERSET_HOME=/var/lib/superset HOME=/var/lib/superset FLASK_APP=superset.app:create_app \
    SCARF_ANALYTICS=false
EXPOSE 8088
ENTRYPOINT ["/app/start.sh"]
