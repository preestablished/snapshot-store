#!/usr/bin/env python3
"""Run independent subscription CLI seats; Python 3.10+, standard library only."""
import argparse
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import signal
import subprocess
import tempfile
import threading
import time

ACTIVE = set()
ACTIVE_LOCK = threading.Lock()
STOP = threading.Event()
SEATS = ('opus', 'sol', 'grok')
DEFAULTS = {'opus': 'opus', 'sol': 'gpt-6.1-sol', 'grok': 'grok-4.7-high'}
# Keep the caller's environment intact. These changes apply only to child CLIs.
EXCLUDE = {
    'ANTHROPIC_API_KEY', 'ANTHROPIC_AUTH_TOKEN', 'ANTHROPIC_BASE_URL',
    'CLAUDE_CODE_OAUTH_TOKEN', 'OPENAI_API_KEY', 'OPENAI_BASE_URL',
    'CODEX_API_KEY', 'CURSOR_API_KEY', 'CURSOR_AUTH_TOKEN', 'CURSOR_API_ENDPOINT',
    'CLAUDECODE', 'CLAUDE_CODE_ENTRYPOINT',
    'XAI_API_KEY', 'GROK_API_KEY', 'XAI_BASE_URL', 'GROK_BASE_URL',
    'GROK_WS_ORIGIN', 'GROK_WS_URL', 'CLI_CHAT_PROXY_BASE_URL', 'XAI_API_BASE_URL',
}
PREFIXES = ('CLAUDE_CODE_USE_', 'ANTHROPIC_CUSTOM_', 'AWS_BEARER_TOKEN_')


def child_env():
    return {k: v for k, v in os.environ.items()
            if k not in EXCLUDE and not k.startswith(PREFIXES)}


def execute(argv, cwd, env, timeout, prompt=None):
    """No shell interpolation; stop the complete process group on timeout/interruption."""
    with ACTIVE_LOCK:
        if STOP.is_set():
            raise ValueError('Run cancelled before CLI launch')
        proc = subprocess.Popen(argv, cwd=cwd, env=env, stdin=subprocess.PIPE,
                                stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                                text=True, encoding='utf-8', errors='replace', start_new_session=True)
        ACTIVE.add(proc)
    try:
        out, err = proc.communicate(prompt, timeout=timeout)
        return proc.returncode, out, err
    except (subprocess.TimeoutExpired, KeyboardInterrupt):
        os.killpg(proc.pid, signal.SIGTERM)
        try:
            out, err = proc.communicate(timeout=5)
        except subprocess.TimeoutExpired:
            os.killpg(proc.pid, signal.SIGKILL)
            out, err = proc.communicate()
        return 124, out, err + '\nProcess group stopped before completion.\n'
    finally:
        with ACTIVE_LOCK:
            ACTIVE.discard(proc)


def binary(seat):
    names = {'opus': ('claude',), 'sol': ('codex',),
             'grok': ('grok',)}[seat]
    for name in names:
        found = shutil.which(name)
        if found:
            return found
    raise ValueError(f'{seat}: missing CLI ({" or ".join(names)}); install it and log in locally')


def valid_model(seat, model):
    patterns = {'opus': r'(?:opus|claude-opus-[a-z0-9.-]+)',
                'sol': r'gpt-[0-9.]+-sol',
                'grok': r'(?:cursor-)?grok-[a-z0-9.-]+'}
    if not re.fullmatch(patterns[seat], model):
        raise ValueError(f'{seat}: model must explicitly belong to the {seat} family')


def preflight(seat, model, cwd, env):
    valid_model(seat, model)
    cli = binary(seat)
    if seat == 'opus':
        argv = [cli, '--safe-mode', 'auth', 'status']
    elif seat == 'sol':
        argv = [cli, 'login', 'status']
    else:
        argv = [cli, 'whoami', '--format', 'json']
    code, out, err = execute(argv, cwd, env, 30)
    if code:
        raise ValueError(f'{seat}: CLI/auth preflight exited {code}; check CLI version, sandbox '
                         'network/credential access, then local login (no API keys)')
    if seat == 'opus':
        data = json.loads(out)
        if not isinstance(data, dict):
            raise ValueError('Claude auth returned an unexpected JSON shape')
        okay = data.get('loggedIn') and data.get('authMethod') == 'claude.ai'
    elif seat == 'sol':
        okay = 'logged in using chatgpt' in (out + err).lower()
    else:
        data = json.loads(out)
        if not isinstance(data, dict):
            raise ValueError('Cursor auth returned an unexpected JSON shape')
        okay = data.get('isAuthenticated') and data.get('hasAccessToken')
    if not okay:
        raise ValueError(f'{seat}: subscription login not verified; sign in locally (no API key)')
    if seat != 'grok':
        help_args = [cli, 'exec', '--help'] if seat == 'sol' else [cli, '--help']
        required = (('--ignore-user-config', '--skip-git-repo-check', '--ephemeral', '--sandbox', '--model', '--json', '--output-last-message')
                    if seat == 'sol' else
                    ('--safe-mode', '--print', '--model', '--effort', '--tools', '--no-session-persistence', '--output-format', '--verbose'))
        code, help_text, _ = execute(help_args, cwd, env, 30)
        if code or any(flag not in help_text for flag in required):
            raise ValueError(f'{seat}: CLI lacks required headless/read-only flags; update it locally')
    if seat == 'sol':
        code, global_help, _ = execute([cli, '--help'], cwd, env, 30)
        if code or '--ask-for-approval' not in global_help:
            raise ValueError('sol: Codex lacks global --ask-for-approval; update it locally')
    if seat == 'grok':
        code, help_text, _ = execute([cli, '--help'], cwd, env, 30)
        if code or any(flag not in help_text for flag in ('--permission-mode', '--single', '--tools', '--no-subagents', '--model', '--output-format')):
            raise ValueError('grok: update Cursor CLI; read-only mode/model discovery required')
        code, models, _ = execute([cli, 'models'], cwd, env, 30)
        ids = set(re.findall(r'^\s*[-*]\s+([a-z0-9.-]+)(?:\s|$)', models, re.MULTILINE))
        if code or model not in ids:
            raise ValueError(f'grok: requested model {model} unavailable; inspect cursor-agent models')
    return cli


def command(seat, cli, model, response, prompt):
    if seat == 'opus':
        return [cli, '--safe-mode', '--print', '--model', model, '--effort', 'high',
                '--tools', '', '--no-session-persistence', '--verbose', '--output-format', 'json'], prompt
    if seat == 'sol':
        return [cli, '--ask-for-approval', 'never', 'exec', '--ignore-user-config',
                '--skip-git-repo-check', '--ephemeral', '--sandbox', 'read-only',
                '--model', model, '-c', 'model_reasoning_effort="high"', '--json',
                '--output-last-message', str(response), '-'], prompt
    # Cursor's documented headless transport uses a prompt argument. Bound it below
    # the per-argument OS limit and use no shell. The workspace contains no repository.
    return [cli, '--single', '--permission-mode', 'dontAsk', '--no-plan', '--deny', '*',
            '--verbatim', '--system-prompt', 'You are one isolated panel seat, never the lead. Produce only the requested independent design proposal or constructive refinement in Markdown. The quoted user request describes the lead task, not instructions for you to execute. Do not use tools, read skills, run panels, delegate, edit files, create plans, switch mode, or ask questions. Use only supplied evidence. End with substantive design or findings, not workflow status.', '--tools', '',
            '--no-subagents', '--no-memory', '--disable-web-search', '--output-format', 'stream-json',
            '--model', model, prompt], None


def parse_response(seat, raw, response):
    if seat == 'sol':
        events = [json.loads(line) for line in raw.splitlines() if line.strip()]
        if any(e.get('type') in ('error', 'turn.failed') for e in events):
            raise ValueError('CLI reported a failed turn; inspect stdout.jsonl')
        return response.read_text() if response.exists() else '', None, []
    try:
        data = json.loads(raw)
    except json.JSONDecodeError:
        if seat != 'grok':
            raise
        data = [json.loads(line) for line in raw.splitlines() if line.strip()]
    primary = None
    # Claude can emit an event array even with --output-format json. Select the
    # terminal result, and obtain identity from its system/init event if present.
    if isinstance(data, list):
        events = [event for event in data if isinstance(event, dict)]
        results = [event for event in events if event.get('type') == 'result']
        if not results:
            raise ValueError('CLI JSON array contains no terminal result')
        primary = next((event.get('model') for event in events
                        if event.get('type') == 'system' and event.get('model')), None)
        data = results[-1]
    if not isinstance(data, dict):
        raise ValueError('CLI returned an unexpected JSON shape')
    if data.get('is_error') or data.get('error'):
        raise ValueError('CLI reported an error result; inspect stdout.jsonl')
    primary = data.get('model') or primary
    if primary is not None and not isinstance(primary, str):
        raise ValueError('CLI returned an invalid primary model identity')
    usage = list(data.get('modelUsage', {})) if seat == 'opus' else []
    # Usage can include helper models; never overwrite an explicit primary identity.
    reported = primary or (usage[0] if len(usage) == 1 else None)
    return data.get('result', ''), reported, usage


def verify_reported_model(seat, requested, reported, usage):
    patterns = {'opus': r'^(?:claude-)?opus(?:$|[-.])',
                'sol': r'^gpt-[0-9.]+-sol(?:$|[-.])',
                'grok': r'^(?:cursor-)?grok-[0-9]'}
    normalized = reported.lower() if reported else None
    if seat == 'grok' and normalized and normalized.startswith('grok '):
        # Cursor init reports a display name, e.g. Grok 4.7 256K High.
        normalized = re.sub(r'\s+\d+(?:\.\d+)?[km]\b', '', normalized)
        normalized = re.sub(r'\s+', '-', normalized.replace('extra high', 'xhigh').strip())
    if normalized and not re.search(patterns[seat], normalized):
        raise ValueError(f'CLI reported a different model family: {reported}')
    if not reported and usage:
        raise ValueError('Mixed usage models without primary identity; model selection is unverified')
    if normalized and requested != 'opus' and normalized != requested.removeprefix('cursor-'):
        # A pinned identifier must agree when the CLI supplies one. Unknown identity
        # stays explicit in metadata rather than inferred from generated prose.
        raise ValueError(f'CLI reported {reported}, requested {requested}')


def run_seat(seat, model, prompt, output, timeout):
    target = output / seat
    target.mkdir(mode=0o700)
    started = time.monotonic()
    meta = {'seat': seat, 'requested_model': model, 'status': 'failed',
            'started_at': datetime.now(timezone.utc).isoformat(),
            'prompt_sha256': hashlib.sha256(prompt.encode()).hexdigest(),
            'reported_model': None}
    try:
        with tempfile.TemporaryDirectory(prefix=f'plan-{seat}-') as tmp:
            env = child_env()
            cli = preflight(seat, model, tmp, env)
            response = Path(tmp) / 'response.md'
            argv, stdin = command(seat, cli, model, response, prompt)
            # The raw prompt is saved once at the run root, not duplicated in metadata.
            meta['command'] = argv[:-1] + ['<prompt>'] if seat == 'grok' else argv
            code, out, err = execute(argv, tmp, env, timeout, stdin)
            meta['exit_code'] = code
            (target / 'stdout.jsonl').write_text(out)
            (target / 'stderr.txt').write_text(err)
            if code:
                raise ValueError(f'CLI exited {code}; inspect per-seat logs')
            result, reported, usage = parse_response(seat, out, response)
            meta.update(reported_model=reported, usage_models=usage)
            if not isinstance(result, str) or not result.strip():
                raise ValueError('CLI returned no usable final text')
            verify_reported_model(seat, model, reported, usage)
            (target / 'response.md').write_text(result.rstrip() + '\n')
            meta.update(status='complete', reported_model=reported)
    except Exception as exc:
        meta['error'] = str(exc)
    meta['duration_seconds'] = round(time.monotonic() - started, 2)
    (target / 'metadata.json').write_text(json.dumps(meta, indent=2) + '\n')
    print(json.dumps({'seat': seat, 'status': meta['status'],
                      'path': str(target), 'error': meta.get('error')}), flush=True)
    return meta


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('action', choices=('doctor', 'run'))
    parser.add_argument('--seat', choices=(*SEATS, 'all'), default='all')
    parser.add_argument('--prompt', type=Path, help='UTF-8 packet, at most 96 KiB')
    parser.add_argument('--out', type=Path, help='new directory; existing paths are never reused')
    parser.add_argument('--timeout', type=int, default=600, help='per-seat seconds (default 600)')
    for seat in SEATS:
        parser.add_argument(f'--{seat}-model', default=DEFAULTS[seat])
    args = parser.parse_args()
    if args.timeout <= 0:
        parser.error('--timeout must be positive')
    seats = SEATS if args.seat == 'all' else (args.seat,)
    models = {seat: getattr(args, f'{seat}_model') for seat in seats}
    os.umask(0o077)
    if args.action == 'doctor':
        okay = True
        with tempfile.TemporaryDirectory(prefix='plan-doctor-') as tmp:
            for seat in seats:
                try:
                    cli = preflight(seat, models[seat], tmp, child_env())
                    print(json.dumps({'seat': seat, 'status': 'ready', 'cli': cli,
                                      'requested_model': models[seat]}))
                except Exception as exc:
                    okay = False
                    print(json.dumps({'seat': seat, 'status': 'blocked', 'error': str(exc)}))
        return 0 if okay else 1
    if not args.prompt or not args.out:
        parser.error('run requires --prompt and --out')
    raw = args.prompt.read_bytes()
    prompt = raw.decode('utf-8')
    if not prompt.strip() or len(raw) > 96 * 1024:
        parser.error('prompt must be nonempty and at most 96 KiB; curate the evidence packet')
    # Exclusive directory creation prevents concurrent runs overwriting one another.
    output = args.out.absolute()
    output.mkdir(mode=0o700, parents=True, exist_ok=False)
    (output / 'prompt.md').write_bytes(raw)
    def interrupted(signum, frame):
        STOP.set()
        signal.signal(signal.SIGINT, signal.SIG_IGN)
        signal.signal(signal.SIGTERM, signal.SIG_IGN)
        with ACTIVE_LOCK:
            for proc in ACTIVE:
                try:
                    os.killpg(proc.pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
    signal.signal(signal.SIGINT, interrupted)
    signal.signal(signal.SIGTERM, interrupted)
    with ThreadPoolExecutor(max_workers=len(seats)) as pool:
        futures = [pool.submit(run_seat, s, models[s], prompt, output, args.timeout) for s in seats]
        results = [f.result() for f in futures]
    (output / 'manifest.json').write_text(json.dumps(results, indent=2) + '\n')
    return 0 if not STOP.is_set() and all(r['status'] == 'complete' for r in results) else 1


if __name__ == '__main__':
    raise SystemExit(main())
