import re, sys
directory = sys.argv[1]
parents = {}
names = set()
COMMANDS = ("closure", "fiber", "generator")

for extension in ["core", "standard", "json", "date", "reflection", "intl", "bcmath", "random", "hash", "spl"]:
    namespace = ""
    for line in open(f"{directory}/{extension}.php", encoding="utf-8"):
        block = re.match(r"^namespace\s*([\w\\]*)\s*[{;]", line)
        if block:
            namespace = block.group(1) + "\\" if block.group(1) else ""
            continue
        declared = re.match(r"^\s*(?:final |abstract |readonly )*class (\w+)(?: extends \\?([\w\\]+))?", line)
        if declared:
            name = namespace + declared.group(1)
            names.add(name.lower())
            parents[name.lower()] = [prefix + (declared.group(2) or "").lower() for prefix in ("", namespace.lower())]


def is_throwable(name):
    return name in ("exception", "error") or any(is_throwable(parent) for parent in parents.get(name, []) if parent != name)


for name in sorted(names):
    print(name + (" throwable" if is_throwable(name) else " commands" if name in COMMANDS else ""))
