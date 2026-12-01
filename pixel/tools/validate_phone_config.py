#!/usr/bin/env python3
import json
import sys


try:
    with open(sys.argv[1], encoding="utf-8") as source:
        config = json.load(source)
    retired = ("dns", "ddns", "remote", "train_bot", "satiksme_bot", "site_notifier", "subscription_bot")
    modules = config.get("modules", {})
    if any(name in modules and modules[name].get("enabled", True) is not False for name in retired) or config.get("ddns", {}).get("enabled", False):
        raise ValueError()
except (OSError, ValueError, TypeError, AttributeError):
    print("Invalid phone configuration or retired workloads enabled; only Ticket and ADB/SSH access belong on the phone (use the VPS)", file=sys.stderr)
    sys.exit(2)
