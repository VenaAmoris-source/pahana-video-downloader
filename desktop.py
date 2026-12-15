"""Windows portable entry point. The socket stays reserved from bind to shutdown."""
import argparse
import asyncio
import os
import secrets
import socket
import sys
import webbrowser

import uvicorn
from starlette.middleware.trustedhost import TrustedHostMiddleware

from app.main import app


class DesktopServer(uvicorn.Server):
    async def startup(self, sockets=None):
        await super().startup(sockets=sockets)
        if self.started:
            print(f"PAHANA is ready at {self.origin}/", flush=True)
            print("Keep this window open. Press Ctrl+C to stop.", flush=True)
            opened = False
            if self.open_browser:
                try:
                    opened = await asyncio.to_thread(webbrowser.open, self.start_url)
                except OSError:
                    pass
            if not opened:
                print("Open this private session link in your browser:", flush=True)
                print(self.start_url, flush=True)


def main():
    parser = argparse.ArgumentParser(description="Run PAHANA on this computer.")
    parser.add_argument("--no-browser", action="store_true", help="Print the private link instead of opening it.")
    args = parser.parse_args()
    secret = secrets.token_urlsafe(36)
    os.environ["PAHANA_API_KEY"] = secret
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as listener:
        listener.setsockopt(socket.SOL_SOCKET, socket.SO_EXCLUSIVEADDRUSE, 1)
        try:
            listener.bind(("127.0.0.1", 8787))
        except OSError as exc:
            if exc.winerror not in (10048, 10013):
                raise
            listener.bind(("127.0.0.1", 0))
        port = listener.getsockname()[1]
        app.add_middleware(TrustedHostMiddleware, allowed_hosts=["127.0.0.1"])
        config = uvicorn.Config(app, host="127.0.0.1", port=port, loop="asyncio", http="h11",
                                ws="none", lifespan="on", proxy_headers=False, access_log=False)
        server = DesktopServer(config)
        server.open_browser = not args.no_browser
        server.origin = f"http://127.0.0.1:{port}"
        server.start_url = f"{server.origin}/#pahana-session={secret}"
        server.run(sockets=[listener])
        return 0 if server.started else 1


if __name__ == "__main__":
    sys.exit(main())
