// Generates resources/js/routes/** and resources/js/wayfinder/index.ts from
// resources/routes/manifest.json, in the shape Laravel Wayfinder produced for the PHP
// application, so the pages keep importing `@/routes/...` unchanged. The Rust test
// `tests/routes_manifest.rs` keeps the manifest in step with the registered routes.
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..', '..');
const manifestPath = join(root, 'resources/routes/manifest.json');
const routesDir = join(root, 'resources/js/routes');
const wayfinderDir = join(root, 'resources/js/wayfinder');

// Route parameters bound to a model, and the key the frontend may pass an object for.
const BINDINGS = {
    current_team: 'slug',
    team: 'slug',
    invitation: 'code',
    campaignEmail: 'tracker',
    campaign: 'id',
    contact: 'id',
    field: 'id',
    folder: 'id',
    list: 'id',
    mailerConnection: 'id',
    placeholder: 'id',
    recipient: 'id',
    signature: 'id',
    step: 'id',
    template: 'id',
    user: 'id',
};

const RESERVED = new Set([
    'switch',
    'delete',
    'default',
    'new',
    'function',
    'import',
    'export',
]);

export function generate() {
    const manifest = JSON.parse(readFileSync(manifestPath, 'utf8'));
    const tree = { routes: [], children: new Map() };

    for (const route of manifest) {
        const segments = route.name.split('.');
        let node = tree;

        if (segments.length === 1) {
            node.routes.push({ ...route, fn: segments[0] });
            continue;
        }

        for (const segment of segments.slice(0, -1)) {
            if (!node.children.has(segment)) {
                node.children.set(segment, { routes: [], children: new Map() });
            }
            node = node.children.get(segment);
        }

        node.routes.push({ ...route, fn: segments.at(-1) });
    }

    rmSync(routesDir, { recursive: true, force: true });
    rmSync(wayfinderDir, { recursive: true, force: true });
    mkdirSync(wayfinderDir, { recursive: true });
    writeFileSync(join(wayfinderDir, 'index.ts'), RUNTIME);

    writeNode(tree, routesDir, []);
}

function writeNode(node, dir, path) {
    mkdirSync(dir, { recursive: true });

    const wayfinder = relative(dir, wayfinderDir).replaceAll('\\', '/');
    const lines = [
        `import { queryParams, type RouteQueryOptions, type RouteDefinition, type RouteFormDefinition, applyUrlDefaults } from '${wayfinder.startsWith('.') ? wayfinder : './' + wayfinder}'`,
    ];
    const members = [];

    // A route and a child namespace may share a name, such as `login` and `login.store`...
    const routeNames = new Set(node.routes.map((route) => route.fn));

    for (const [name, child] of node.children) {
        const ident = identifier(name);
        const alias = routeNames.has(name) ? `${ident}Routes` : ident;
        lines.push(`import ${alias} from './${name}'`);
        writeNode(child, join(dir, name), [...path, name]);

        if (!routeNames.has(name)) {
            members.push([name, alias]);
        }
    }

    for (const route of node.routes) {
        const ident = identifier(route.fn);
        lines.push('', ...routeFunction(ident, route));

        const child = node.children.get(route.fn);
        members.push([
            route.fn,
            child ? `Object.assign(${ident}, ${ident}Routes)` : ident,
        ]);
    }

    const name = path.length ? identifier(path.at(-1)) : 'routes';
    lines.push('', `const ${name}Namespace = {`);
    for (const [key, value] of members) {
        lines.push(`    ${JSON.stringify(key)}: ${value},`);
    }
    lines.push('}', '', `export default ${name}Namespace`, '');

    writeFileSync(join(dir, 'index.ts'), lines.join('\n'));
}

function routeFunction(ident, route) {
    const params = [...route.uri.matchAll(/\{(\w+)(?::(\w+))?(\?)?\}/g)].map(
        (match) => ({
            name: match[1],
            key: match[2] ?? BINDINGS[match[1]],
            optional: Boolean(match[3]),
        }),
    );
    const url = route.uri.replace(/\{(\w+):\w+\}/g, '{$1}');
    const method = route.methods[0];
    const argsType = argumentType(params);
    const signature = params.length
        ? `(args: ${argsType}, options?: RouteQueryOptions)`
        : `(options?: RouteQueryOptions)`;
    const call = params.length ? '(args, options)' : '(options)';
    const formMethod = method === 'get' ? 'get' : 'post';
    const spoof = method !== 'get' && method !== 'post';
    const formOptions = spoof
        ? `{ [options?.mergeQuery ? 'mergeQuery' : 'query']: { _method: '${method.toUpperCase()}', ...(options?.query ?? options?.mergeQuery ?? {}) } }`
        : 'options';
    const formCall = params.length
        ? `(args, ${formOptions})`
        : `(${formOptions})`;

    const lines = [
        `/** @route '${route.uri}' */`,
        `export const ${ident} = ${signature}: RouteDefinition<'${method}'> => ({`,
        `    url: ${ident}.url${call},`,
        `    method: '${method}',`,
        `})`,
        '',
        `${ident}.definition = {`,
        `    methods: ${JSON.stringify(route.methods)},`,
        `    url: '${url}',`,
        `} satisfies RouteDefinition<${JSON.stringify(route.methods)}>`,
        '',
        `${ident}.url = ${signature} => {`,
    ];

    if (params.length) {
        const [first] = params;

        if (params.length === 1) {
            lines.push(
                `    if (typeof args === 'string' || typeof args === 'number') {`,
                `        args = { ${first.name}: args }`,
                `    }`,
            );

            if (first.key) {
                lines.push(
                    `    if (typeof args === 'object' && !Array.isArray(args) && '${first.key}' in args) {`,
                    `        args = { ${first.name}: args.${first.key} }`,
                    `    }`,
                );
            }
        }

        lines.push(
            `    if (Array.isArray(args)) {`,
            `        args = {`,
            ...params.map(
                (param, index) => `            ${param.name}: args[${index}],`,
            ),
            `        }`,
            `    }`,
            '',
            `    args = applyUrlDefaults(args)`,
            '',
            `    const parsedArgs = {`,
            ...params.map((param) =>
                param.key
                    ? `        ${param.name}: typeof args.${param.name} === 'object' ? args.${param.name}.${param.key} : args.${param.name},`
                    : `        ${param.name}: args.${param.name},`,
            ),
            `    }`,
            '',
            `    return ${ident}.definition.url`,
            ...params.map(
                (param) =>
                    `        .replace('{${param.name}}', ${param.optional ? `parsedArgs.${param.name}?.toString() ?? ''` : `parsedArgs.${param.name}.toString()`})`,
            ),
            `        .replace(/\\/+$/, '') + queryParams(options)`,
        );
    } else {
        lines.push(`    return ${ident}.definition.url + queryParams(options)`);
    }

    lines.push('}', '');

    for (const verb of route.methods) {
        lines.push(
            `${ident}.${verb} = ${signature}: RouteDefinition<'${verb}'> => ({`,
            `    url: ${ident}.url${call},`,
            `    method: '${verb}',`,
            `})`,
            '',
        );
    }

    lines.push(
        `const ${ident}Form = ${signature}: RouteFormDefinition<'${formMethod}'> => ({`,
        `    action: ${ident}.url${formCall},`,
        `    method: '${formMethod}',`,
        `})`,
        '',
    );

    for (const verb of route.methods.filter((verb) => verb !== 'head')) {
        lines.push(
            `${ident}Form.${verb} = ${signature}: RouteFormDefinition<'${formMethod}'> => ({`,
            `    action: ${ident}.url${formCall},`,
            `    method: '${formMethod}',`,
            `})`,
            '',
        );
    }

    lines.push(`${ident}.form = ${ident}Form`);

    return lines;
}

function argumentType(params) {
    if (!params.length) {
        return '';
    }

    const type = (param) =>
        param.key
            ? `string | number | { ${param.key}: string | number }`
            : 'string | number';
    const object = `{ ${params.map((param) => `${param.name}${param.optional ? '?' : ''}: ${type(param)}`).join(', ')} }`;
    const tuple = `[${params.map((param) => `${param.name}: ${type(param)}`).join(', ')}]`;

    return params.length === 1
        ? `${object} | ${tuple} | ${type(params[0])}`
        : `${object} | ${tuple}`;
}

function identifier(name) {
    const camel = name.replace(/[-_](\w)/g, (_, letter) =>
        letter.toUpperCase(),
    );

    return RESERVED.has(camel) ? `${camel}Method` : camel;
}

const RUNTIME = `export type QueryParams = {
    [key: string]: string | number | boolean | (string | number)[] | null | undefined | QueryParams;
};

type Method = 'get' | 'post' | 'put' | 'delete' | 'patch' | 'head' | 'options';
type UrlDefaults = Record<string, unknown>;

let urlDefaults: () => UrlDefaults = () => ({});

export type RouteDefinition<TMethod extends Method | Method[]> = {
    url: string;
} & (TMethod extends Method[] ? { methods: TMethod } : { method: TMethod });

export type RouteFormDefinition<TMethod extends Method> = {
    action: string;
    method: TMethod;
};

export type RouteQueryOptions = {
    query?: QueryParams;
    mergeQuery?: QueryParams;
};

const getValue = (value: string | number | boolean) => {
    if (value === true) {
        return '1';
    }

    if (value === false) {
        return '0';
    }

    return value.toString();
};

const addNestedParams = (obj: QueryParams, prefix: string, params: URLSearchParams) => {
    Object.entries(obj).forEach(([subKey, value]) => {
        if (value === undefined) return;

        const paramKey = \`\${prefix}[\${subKey}]\`;

        if (Array.isArray(value)) {
            value.forEach((v) => params.append(\`\${paramKey}[]\`, getValue(v)));
        } else if (value !== null && typeof value === 'object') {
            addNestedParams(value, paramKey, params);
        } else if (['string', 'number', 'boolean'].includes(typeof value)) {
            params.set(paramKey, getValue(value as string | number | boolean));
        }
    });
};

const clearParamFamily = (params: URLSearchParams, key: string) => {
    const toDelete = new Set<string>();

    params.forEach((_, paramKey) => {
        if (paramKey === key || paramKey.startsWith(\`\${key}[\`)) {
            toDelete.add(paramKey);
        }
    });

    toDelete.forEach((paramKey) => params.delete(paramKey));
};

export const queryParams = (options?: RouteQueryOptions) => {
    if (!options || (!options.query && !options.mergeQuery)) {
        return '';
    }

    const query = options.query ?? options.mergeQuery;
    const includeExisting = options.mergeQuery !== undefined;

    const params = new URLSearchParams(includeExisting && typeof window !== 'undefined' ? window.location.search : '');

    for (const key in query) {
        const queryValue = query[key];

        if (includeExisting) {
            clearParamFamily(params, key);
        }

        if (queryValue === undefined || queryValue === null) {
            continue;
        }

        if (Array.isArray(queryValue)) {
            queryValue.forEach((value) => {
                params.append(\`\${key}[]\`, value.toString());
            });
        } else if (typeof queryValue === 'object') {
            addNestedParams(queryValue, key, params);
        } else {
            params.set(key, getValue(queryValue));
        }
    }

    const str = params.toString();

    return str.length > 0 ? \`?\${str}\` : '';
};

export const setUrlDefaults = (params: UrlDefaults | (() => UrlDefaults)) => {
    urlDefaults = typeof params === 'function' ? params : () => params;
};

export const addUrlDefault = (key: string, value: string | number | boolean) => {
    const previousDefaults = urlDefaults;

    urlDefaults = () => ({
        ...previousDefaults(),
        [key]: value,
    });
};

export const applyUrlDefaults = <T extends UrlDefaults | undefined>(existing: T): T => {
    const existingParams = { ...(existing ?? ({} as UrlDefaults)) };
    const defaultParams = urlDefaults();

    for (const key in defaultParams) {
        if (existingParams[key] === undefined && defaultParams[key] !== undefined) {
            (existingParams as Record<string, unknown>)[key] = defaultParams[key];
        }
    }

    return existingParams as T;
};
`;

export function routesPlugin() {
    return {
        name: 'campaigns-routes',
        buildStart() {
            generate();
        },
        configureServer(server) {
            server.watcher.add(manifestPath);
            server.watcher.on('change', (file) => {
                if (file === manifestPath) {
                    generate();
                }
            });
        },
    };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
    generate();
}
