"""Package the release executables and third-party notices with Python 3.11+ and NSIS."""
from pathlib import Path
import argparse
import hashlib
import struct
import subprocess
import tomllib
import zipfile

root = Path(__file__).resolve().parents[1]
dist = root / 'dist'
version = tomllib.loads((root/'crates/desktop/Cargo.toml').read_text())['package']['version']
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--release', type=Path, default=root/'target/release')
parser.add_argument('--notices', type=Path, required=True)
parser.add_argument('--makensis', default='makensis')
args = parser.parse_args()
dist.mkdir(exist_ok=True)


def icon():
    # 32-bit ICO with multiple DPI variants. Rows are bottom up in DIBs.
    sizes = [16, 24, 32, 48, 64, 128]
    entries = bytearray(struct.pack('<HHH', 0, 1, len(sizes)))
    images = bytearray()
    for n in sizes:
        data = bytearray()
        for y in range(n):
            for x in range(n):
                u, v = (x+.5)/n, (y+.5)/n
                d = max(abs(u-.5)-.30, 0)**2 + max(abs(v-.5)-.30, 0)**2
                pixel = (34, 28, 23, 255) if d < .19**2 else (0, 0, 0, 0)
                for i, height in enumerate([.12, .23, .33, .19, .105]):
                    dx, dy = u-(.18+i*.16), max(abs(v-.5)-height+.035, 0)
                    if dx**2 + dy**2 < .045**2:
                        pixel = (194, 226, 78, 255)
                data.extend(pixel)
        data.extend(bytes(((n+31)//32)*4*n))
        image = struct.pack('<IiiHHIIiiII', 40, n, 2*n, 1, 32, 0, len(data), 0, 0, 0, 0)+data
        entries.extend(struct.pack('<BBBBHHII', n, n, 0, 0, 1, 32, len(image),
                                   6+len(sizes)*16+len(images)))
        images.extend(image)
    return entries+images


assets = ['OpenSMSL.exe', 'opensmsl-cli.exe']
files = {n: (args.release/n).read_bytes() for n in assets}
files['NOTICES.txt'] = args.notices.read_bytes()
if not files['NOTICES.txt'].strip():
    raise ValueError('Empty notices')
files['OpenSMSL.ico'] = icon()
for name in ['README.md', 'CHANGELOG.md', 'PROGRESS.md', 'PROTOCOL.md', 'LICENSE',
             'docs/GUIDE.md', 'docs/TESTING.md', 'examples/Desk-cut.json', 'examples/Gentle.txt']:
    files[name] = (root/name).read_bytes()
archive = f'OpenSMSL-{version}-windows-x64.zip'
setup = f'OpenSMSL-{version}-Setup-x64.exe'
add, remove = [], []
with zipfile.ZipFile(dist/archive,'w',zipfile.ZIP_DEFLATED,compresslevel=9) as z:
    for name, data in files.items():
        f = dist/name
        f.parent.mkdir(exist_ok=True)
        f.write_bytes(data)
        z.writestr(name, data)
        add.append(f'SetOutPath "$INSTDIR\\{Path(name).parent}"\nFile "..\\dist\\{Path(name)}"')
        remove.append(f'Delete "$INSTDIR\\{Path(name)}"')
with zipfile.ZipFile(dist/archive) as z:
    assert all(z.read(n) == data for n,data in files.items())
(dist/'payload.nsh').write_text('\n'.join(add)+'\n')
(dist/'remove.nsh').write_text('\n'.join(remove)+'\n')
size = sum(map(len,files.values()))//1024 + 120
subprocess.run([args.makensis, '/V2', f'/DVERSION={version}', f'/DSIZEKB={size}',
                str(root/'installer/OpenSMSL.nsi')], check=True)
sums = ''.join(f'{hashlib.sha256((dist/n).read_bytes()).hexdigest()}  {n}\n'
               for n in [archive, setup, *assets])
(dist/'SHA256SUMS.txt').write_text(sums, encoding='ascii')
print(sums)
