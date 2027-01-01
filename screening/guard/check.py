"""Run decision tests on a dry-run revision only, without publishing budget events."""
import base64
import concurrent.futures
import json
import subprocess
import time
import urllib.request

PATH = 'projects/example-nenga-2027/locations/us-central1/workflows/nenga-cost-guard'
BUDGET = '00000000-0000-0000-0000-000000000000'
token = subprocess.check_output(['gcloud', 'auth', 'print-access-token'], text=True).strip()


def api(host, path, data=None):
    req = urllib.request.Request('https://' + host + '.googleapis.com/v1/' + path,
        headers={'Authorization': 'Bearer ' + token, 'Content-Type': 'application/json'},
        data=json.dumps(data).encode() if data else None)
    with urllib.request.urlopen(req, timeout=20) as response:
        return json.load(response)


def check(case):
    amount, expected, currency, budget = case
    report = dict(costAmount=amount, currencyCode=currency, budgetAmount=500)
    msg = dict(attributes=dict(budgetId=budget), data=base64.b64encode(json.dumps(report).encode()).decode())
    event = dict(simulation=True, data=dict(message=msg))
    execution = api('workflowexecutions', PATH + '/executions', dict(argument=json.dumps(event)))
    for _ in range(15):
        result = api('workflowexecutions', execution['name'])
        if result['state'] == 'SUCCEEDED':
            actual = json.loads(result['result'])
            print(amount, currency, actual, flush=True)
            assert actual == expected
            return
        if result['state'] == 'FAILED':
            raise RuntimeError(result['error'])
        time.sleep(1)
    raise TimeoutError()


if __name__ == '__main__':
    workflow = api('workflows', PATH)
    if workflow.get('userEnvVars', {}).get('ENFORCE') != 'no':
        raise SystemExit('Refusing to send simulated amounts to a live guard')
    cases = [(n, result, 'JPY', BUDGET) for n, result in [
        (199.99, 'below'), (200, 'warning'), (399.99, 'warning'), (400, 'would-stop'),
        (499.99, 'would-stop'), (500, 'would-unlink'), (605, 'would-unlink')]]
    cases += [(600, 'ignored', 'USD', BUDGET), (600, 'ignored', 'JPY', 'wrong')]
    with concurrent.futures.ThreadPoolExecutor(3) as pool:
        list(pool.map(check, cases))
