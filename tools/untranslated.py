"""Lists string literals with letters that are not wrapped in t( / tf( / en( (a help for plan M31, not a test)."""
import re, sys, pathlib
lit = re.compile(r'"((?:[^"\\]|\\.)*)"')
for f in sys.argv[1:]:
    intest = False
    for n, line in enumerate(pathlib.Path(f).read_text(encoding="utf-8").splitlines(), 1):
        if line.strip().startswith("#[cfg(test)]"):
            intest = True
        if intest or line.strip().startswith("//"):
            continue
        for m in lit.finditer(line):
            s = m.group(1)
            pre = line[:m.start()]
            if not re.search(r"[A-Za-z]{2,}", s) or re.search(r"(\bt|\btf|\ben)\($", pre):
                continue
            if re.search(r"(BT_|include_|env!|var_os|var\(|info!|warn!|error!|debug!|panic!|expect\(|#\[|\.png|\.txt|\.wav|\.ogg)", line):
                continue
            print(f"{f}:{n}: {line.strip()[:150]}")
