import re, sys
directory = sys.argv[1]
names = {}


def parameters(signature):
    depth = 0
    quote = None
    current = ""
    result = []
    for character in signature[1:]:
        if quote:
            current += character
            if character == quote:
                quote = None
            continue
        if character in "'\"":
            quote = character
        elif character in "([{":
            depth += 1
        elif character in ")]}":
            if depth == 0:
                break
            depth -= 1
        elif character == "," and depth == 0:
            result.append(current)
            current = ""
            continue
        current += character
    if current.strip():
        result.append(current)
    return result


def record(name, signature):
    references = set()
    for position, parameter in enumerate(parameters(signature)):
        reference = re.search(r"&\s*(\.\.\.)?\$\w+", re.sub(r"#\[.*?\]", "", parameter, flags=re.S))
        if reference:
            references.add(f"{position}+" if reference.group(1) else str(position))
    returned = re.search(r"\)\s*:\s*([^{;]+?)\s*[{;]", signature)
    result = re.sub(r"\s+", "", returned.group(1)).lower() if returned else "mixed"
    old = names.get(name)
    if old is not None and old[0] != result:
        result = "mixed"
    names[name] = (result, references | (old[1] if old is not None else set()))


for extension in ["core", "standard", "mbstring", "json", "date", "intl", "ctype", "bcmath", "pcre", "random", "hash", "spl"]:
    blocks = False
    namespace = None
    current = None
    signature = ""
    for line in open(f"{directory}/{extension}.php", encoding="utf-8"):
        if current is not None:
            signature += line
            if "{" in line or line.rstrip().endswith(";"):
                record(current, signature)
                current = None
            continue
        block = re.match(r"^namespace\s*([\w\\]*)\s*\{", line)
        if block:
            blocks = True
            namespace = block.group(1)
            continue
        function = re.match(r"^( *)function\s+&?\s*(\w+)\s*\((.*)", line, re.S)
        if not function:
            continue
        indent = len(function.group(1))
        if (not blocks and indent == 0) or (blocks and namespace == "" and indent == 4):
            current = function.group(2).lower()
            signature = "(" + function.group(3)
            if "{" in line or line.rstrip().endswith(";"):
                record(current, signature)
                current = None
print("\n".join(f"{name} {result}" + (" &" + ",".join(sorted(references)) if references else "") for name, (result, references) in sorted(names.items())))
