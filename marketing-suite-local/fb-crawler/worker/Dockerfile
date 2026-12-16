FROM python:3.12-slim

ENV PYTHONUNBUFFERED=1 \
    FB_USER_DATA_DIR=/data/fb-profile

WORKDIR /app

# Playwright's --with-deps pulls the system libraries Chromium needs.
COPY worker/requirements.txt /app/worker/requirements.txt
RUN pip install --no-cache-dir -r /app/worker/requirements.txt \
    && python -m playwright install --with-deps chromium

COPY worker/ /app/worker/

# The Facebook browser profile (created once by a human on the server)
# and an optional cookies file for facebook-scraper live in this volume.
VOLUME ["/data"]
EXPOSE 8000

CMD ["uvicorn", "worker.app:app", "--host", "0.0.0.0", "--port", "8000"]
