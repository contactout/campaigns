// k6 load script for the Campaigns PHP-vs-Rust benchmark.
//
// One script, one scenario per invocation, selected with MODE. Tracking pools
// are read from files next to this script (trackers.txt, clicks.txt), built
// from the seeded database.
import exec from 'k6/execution';
import http from 'k6/http';

// 302 is a valid answer for the click redirect and the login POST; only 4xx/5xx
// count as errors.
http.setResponseCallback(http.expectedStatuses({ min: 200, max: 399 }));

const BASE = __ENV.BASE_URL;
const MODE = __ENV.MODE;
const TEAM = __ENV.TEAM || 'bench';
const CAMPAIGN_ID = __ENV.CAMPAIGN_ID || '1';

let pool = [];
if (MODE === 'open' || MODE === 'click') {
    pool = open(MODE === 'open' ? 'trackers.txt' : 'clicks.txt')
        .split('\n')
        .map((line) => line.trim())
        .filter((line) => line.length > 0);
}

const headers = {};
if (__ENV.COOKIE) {
    headers['Cookie'] = __ENV.COOKIE;
}
if (__ENV.INERTIA_VERSION) {
    headers['X-Inertia-Version'] = __ENV.INERTIA_VERSION;
}
if (MODE === 'contacts' || MODE === 'campaign') {
    headers['X-Inertia'] = 'true';
}

function url() {
    switch (MODE) {
        case 'up':
            return `${BASE}/up`;
        case 'login':
            return `${BASE}/login`;
        case 'dashboard':
            return `${BASE}/${TEAM}/dashboard`;
        case 'contacts':
            return `${BASE}/${TEAM}/contacts`;
        case 'campaign':
            return `${BASE}/${TEAM}/campaigns/${CAMPAIGN_ID}`;
        case 'open':
        case 'click': {
            // iterationInTest is unique for every iteration of the whole test,
            // so each request in a run hits a distinct tracker/hash until the
            // pool wraps.
            const i = exec.scenario.iterationInTest;
            return BASE + pool[i % pool.length];
        }
        default:
            throw new Error(`unknown MODE ${MODE}`);
    }
}

export default function () {
    http.get(url(), {
        headers,
        redirects: MODE === 'click' ? 0 : 10,
    });
}

export function handleSummary(data) {
    const metrics = data.metrics;
    const summary = {
        rps: metrics.http_reqs.values.rate,
        count: metrics.http_reqs.values.count,
        p50: metrics.http_req_duration.values['p(50)'],
        p95: metrics.http_req_duration.values['p(95)'],
        p99: metrics.http_req_duration.values['p(99)'],
        error_rate: metrics.http_req_failed.values.rate,
    };

    return {
        [__ENV.OUT]: JSON.stringify(summary, null, 2),
    };
}
