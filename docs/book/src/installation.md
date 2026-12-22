# Instalación Universal y NixOS

Aether Engine soporta instalación en **espacio de usuario** mediante `packaging/aether-setup.sh`, recetas nativas por distribución (`packaging/{arch,fedora,opensuse}`) y despliegue declarativo en **NixOS / Home Manager** con `flake.nix`.

## 1. Instalador universal en espacio de usuario (`packaging/aether-setup.sh`)

`packaging/aether-setup.sh` **nunca invoca `sudo`**, rechaza ejecutarse como `root`, detecta automáticamente la familia de distribución (`arch`, `fedora`, `opensuse` o `generic`) y crea respaldos no destructivos `.aether.bak` antes de sobrescribir cualquier archivo existente del usuario.

### Auditoría de dependencias (solo lectura)

```bash
./packaging/aether-setup.sh --check
```

Si falta algún paquete del sistema, el script muestra el comando exacto para tu gestor (`pacman`, `dnf`, `zypper` o referencia genérica) para que lo ejecutes de forma controlada.

### Previsualización sin escribir en disco

```bash
./packaging/aether-setup.sh --dry-run
```

### Instalación en `~/.local` y `~/.config/systemd/user/`

```bash
./packaging/aether-setup.sh --apply
```

Opciones útiles:

| Opción | Descripción |
| :--- | :--- |
| `--prefix <dir>` | Prefijo para `bin/aetherd` y `bin/aetherctl` (por defecto `~/.local`). |
| `--config-home <dir>` | Directorio XDG de configuración (por defecto `${XDG_CONFIG_HOME:-~/.config}`). |
| `--data-home <dir>` | Directorio XDG de datos para `shell/` y `.desktop` (por defecto `${XDG_DATA_HOME:-~/.local/share}`). |
| `--shell-mode <copy\|link>` | Copia `shell/` a `data-home` o apunta `aether-shell.service` directamente al repositorio. |
| `--skip-build` | Reutiliza `target/release/{aetherd,aetherctl}` sin invocar `cargo build`. |
| `--no-systemd` | Omite la creación de `aetherd.service` y `aether-shell.service`. |
| `--enable-services` | Ejecuta `systemctl --user daemon-reload && enable` sobre `graphical-session.target`. |

## 2. Dependencias por distribución

### Arch Linux / CachyOS / EndeavourOS

Receta base en `packaging/arch/PKGBUILD`:

```bash
sudo pacman -S --needed rust cargo qt6-declarative qt6-shadertools \
  qt6-multimedia qt6-multimedia-ffmpeg ffmpeg imagemagick librsvg \
  hyprcursor grim slurp wl-clipboard wireplumber
```

### Fedora

Receta base en `packaging/fedora/aether-engine.spec`:

```bash
sudo dnf install rust cargo qt6-qtdeclarative qt6-qtshadertools-devel \
  qt6-qtmultimedia ffmpeg-free ImageMagick librsvg2-tools grim slurp \
  wl-clipboard wireplumber
```

### openSUSE (Tumbleweed / Leap)

Receta base en `packaging/opensuse/aether-engine.spec`:

```bash
sudo zypper install rust cargo qt6-declarative-imports qt6-shadertools-devel \
  qt6-multimedia-imports ffmpeg ImageMagick rsvg-convert grim slurp \
  wl-clipboard wireplumber
```

## 3. NixOS y Home Manager (`flake.nix`)

La raíz del repositorio expone un `flake.nix` reproducible (`x86_64-linux` y `aarch64-linux`) que consume directamente `Cargo.lock` y reutiliza `packaging/nixos/home-manager-module.nix`.

### Compilar o entrar al entorno de desarrollo

```bash
nix build .#aether-engine
nix develop
```

### Integración con Home Manager

```nix
{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    home-manager.url = "github:nix-community/home-manager";
    aether-engine.url = "github:cesarsoriano-dev/aether-engine";
  };

  outputs = { nixpkgs, home-manager, aether-engine, ... }: {
    homeConfigurations."usuario" = home-manager.lib.homeManagerConfiguration {
      pkgs = nixpkgs.legacyPackages.x86_64-linux;
      modules = [
        aether-engine.homeManagerModules.default
        {
          services.aether-engine = {
            enable = true;
            enableVideoWallpapers = true;
          };
        }
      ];
    };
  };
}
```

## 4. Verificación post-instalación

```bash
aetherctl doctor
aetherctl status
```

Siguiente paso: [Temas, Packs y Descarga Resumible](./themes-and-packs.md).
