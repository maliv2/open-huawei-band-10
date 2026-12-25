"""Check the Git index without reading local archives or revealing file contents."""
import fnmatch
import subprocess
from pathlib import PurePosixPath

private = (
    "agents.md", "handoff.md", ".env", ".env.*", "*.key", "*.pem", "*.p12",
    "*.mobileprovision", "*.ipa*", "*.apk", "*.aab", "*.pcap*", "*.btsnoop", "*.bandvault",
    "*.sqlite*", "*.db", "*.db-*", "*.csv", "*.tsv", "*.log", "*.hwt",
    "export.xml", "export.zip", "*.pyc",
)
folders = {"backups", "exports", "target", ".antigravity-local", "__pycache__", "apple_health_export", ".gradle", ".kotlin"}
files = subprocess.check_output(["git", "ls-files", "-z"]).decode().split("\0")
for name in filter(None, files):
    path = PurePosixPath(name.lower())
    if path.name == ".env.example":
        continue
    if folders.intersection(path.parts) or any(fnmatch.fnmatchcase(path.name, p) for p in private):
        raise SystemExit("Remove private data or generated files from the Git index.")
    if path.suffix == ".json" and not (
        (path.is_relative_to("ios/assets.xcassets") and path.name == "contents.json")
        or path.match("locales/*.json")
        or path.match("omarchy/mali.band-panel/i18n/*.json")
        or str(path) == "omarchy/mali.band-panel/manifest.json"
    ):
        raise SystemExit("Check unexpected JSON for exported data before allowing it.")
