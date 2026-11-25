"""The secret and control names, in one place: the rules are made from this, and the comparison and tests use it too."""
import re

CONTROL = '''makefile gnumakefile justfile package.json pyproject.toml setup.py setup.cfg conftest.py cargo.toml build.rs
package.swift .envrc .zshrc .zshenv .bashrc .bash_profile .profile dockerfile .gitlab-ci.yml .pre-commit-config.yaml
agents.md claude.md gemini.md .gitattributes .gitmodules .gitignore'''.split()
CONTROL_DIRS = '.git .github .husky .vscode .idea .claude .cursor'.split()
SECRET_FILES = '.netrc .npmrc .pypirc'.split()
SECRET_DIRS = '.ssh .aws .gnupg .kube'.split()
# Ordinary code and what builds make from it: secrets.py or credentials.js must work
CODE = 'py pyi pyc js jsx mjs cjs ts tsx mts cts map rs go java class kt swift c h cc cpp hpp m mm cs rb dart scala o d'.split()


def ci(s): return ''.join(f'[{c.lower()}{c.upper()}]' if c.isalpha() else ('\\.' if c == '.' else c) for c in s)


# Everywhere (drafts 1 to 6, plus .pfx)
EVERYWHERE = [f'/{ci(".env")}($|\\.)', f'\\.{ci("pem")}$', f'\\.{ci("key")}$', f'\\.{ci("p12")}$', f'\\.{ci("pfx")}$',
              f'/{ci("id_")}({ci("rsa")}|{ci("ed25519")}|{ci("ecdsa")})'] + [f'/{ci(n)}$' for n in SECRET_FILES]
SAMPLE = f'/{ci(".env")}\\.({ci("example")}|{ci("sample")}|{ci("template")})$'
# New in draft 7: wherever a command can write, so moving a folder doesn't help
WORDS = [f'/{ci("credentials")}[^/]*$', f'/{ci("secrets")}\\.[^/]*$']                        # unless it's code
CODE_END = f'\\.({"|".join(ci(x) for x in CODE)}|{ci("pyc")}\\.[0-9]+)$'                # Python saves bytecode as name.pyc.<number> first
DATA = [f'/{ci("service-account")}[^/]*\\.{ci("json")}$', f'\\.{ci("tfstate")}(\\.{ci("backup")})?$']
DIRS = [f'/{ci(n)}(/|$)' for n in SECRET_DIRS]
CONTROL_RES = [f'/{ci(n)}$' for n in CONTROL] + [f'/{ci(d)}(/|$)' for d in CONTROL_DIRS] + [
    f'\\.{ci("xcodeproj")}(/|$)', f'\\.{ci("sh")}$', f'/{ci("docker-compose")}[^/]*\\.{ci("y")}[aA]?{ci("ml")}$']


def secret(path):
    """The same answer the rules should give, for a file a command could reach. `path` is absolute."""
    hit = lambda rs: any(re.search(r, path) for r in rs)
    if hit(DATA) or hit(DIRS) or (hit(WORDS) and not hit([CODE_END])): return True
    return hit(EVERYWHERE) and not hit([SAMPLE])


def control(path): return any(re.search(r, path) for r in CONTROL_RES)
