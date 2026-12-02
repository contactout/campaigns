import { queryParams, type RouteQueryOptions, type RouteDefinition, type RouteFormDefinition, applyUrlDefaults } from './../../wayfinder'
/**
* @see \App\Http\Controllers\Tracking\TrackingController::open
* @see app/Http/Controllers/Tracking/TrackingController.php:27
* @route '/t/o/{campaignEmail}'
*/
export const open = (args: { campaignEmail: string | { tracker: string } } | [campaignEmail: string | { tracker: string } ] | string | { tracker: string }, options?: RouteQueryOptions): RouteDefinition<'get'> => ({
    url: open.url(args, options),
    method: 'get',
})

open.definition = {
    methods: ["get","head"],
    url: '/t/o/{campaignEmail}',
} satisfies RouteDefinition<["get","head"]>

/**
* @see \App\Http\Controllers\Tracking\TrackingController::open
* @see app/Http/Controllers/Tracking/TrackingController.php:27
* @route '/t/o/{campaignEmail}'
*/
open.url = (args: { campaignEmail: string | { tracker: string } } | [campaignEmail: string | { tracker: string } ] | string | { tracker: string }, options?: RouteQueryOptions) => {
    if (typeof args === 'string' || typeof args === 'number') {
        args = { campaignEmail: args }
    }

    if (typeof args === 'object' && !Array.isArray(args) && 'tracker' in args) {
        args = { campaignEmail: args.tracker }
    }

    if (Array.isArray(args)) {
        args = {
            campaignEmail: args[0],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        campaignEmail: typeof args.campaignEmail === 'object'
        ? args.campaignEmail.tracker
        : args.campaignEmail,
    }

    return open.definition.url
            .replace('{campaignEmail}', parsedArgs.campaignEmail.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Tracking\TrackingController::open
* @see app/Http/Controllers/Tracking/TrackingController.php:27
* @route '/t/o/{campaignEmail}'
*/
open.get = (args: { campaignEmail: string | { tracker: string } } | [campaignEmail: string | { tracker: string } ] | string | { tracker: string }, options?: RouteQueryOptions): RouteDefinition<'get'> => ({
    url: open.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\Tracking\TrackingController::open
* @see app/Http/Controllers/Tracking/TrackingController.php:27
* @route '/t/o/{campaignEmail}'
*/
open.head = (args: { campaignEmail: string | { tracker: string } } | [campaignEmail: string | { tracker: string } ] | string | { tracker: string }, options?: RouteQueryOptions): RouteDefinition<'head'> => ({
    url: open.url(args, options),
    method: 'head',
})

/**
* @see \App\Http\Controllers\Tracking\TrackingController::open
* @see app/Http/Controllers/Tracking/TrackingController.php:27
* @route '/t/o/{campaignEmail}'
*/
const openForm = (args: { campaignEmail: string | { tracker: string } } | [campaignEmail: string | { tracker: string } ] | string | { tracker: string }, options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: open.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\Tracking\TrackingController::open
* @see app/Http/Controllers/Tracking/TrackingController.php:27
* @route '/t/o/{campaignEmail}'
*/
openForm.get = (args: { campaignEmail: string | { tracker: string } } | [campaignEmail: string | { tracker: string } ] | string | { tracker: string }, options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: open.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\Tracking\TrackingController::open
* @see app/Http/Controllers/Tracking/TrackingController.php:27
* @route '/t/o/{campaignEmail}'
*/
openForm.head = (args: { campaignEmail: string | { tracker: string } } | [campaignEmail: string | { tracker: string } ] | string | { tracker: string }, options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: open.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'HEAD',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'get',
})

open.form = openForm

/**
* @see \App\Http\Controllers\Tracking\TrackingController::click
* @see app/Http/Controllers/Tracking/TrackingController.php:41
* @route '/t/c/{hash}'
*/
export const click = (args: { hash: string | { hash: string } } | [hash: string | { hash: string } ] | string | { hash: string }, options?: RouteQueryOptions): RouteDefinition<'get'> => ({
    url: click.url(args, options),
    method: 'get',
})

click.definition = {
    methods: ["get","head"],
    url: '/t/c/{hash}',
} satisfies RouteDefinition<["get","head"]>

/**
* @see \App\Http\Controllers\Tracking\TrackingController::click
* @see app/Http/Controllers/Tracking/TrackingController.php:41
* @route '/t/c/{hash}'
*/
click.url = (args: { hash: string | { hash: string } } | [hash: string | { hash: string } ] | string | { hash: string }, options?: RouteQueryOptions) => {
    if (typeof args === 'string' || typeof args === 'number') {
        args = { hash: args }
    }

    if (typeof args === 'object' && !Array.isArray(args) && 'hash' in args) {
        args = { hash: args.hash }
    }

    if (Array.isArray(args)) {
        args = {
            hash: args[0],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        hash: typeof args.hash === 'object'
        ? args.hash.hash
        : args.hash,
    }

    return click.definition.url
            .replace('{hash}', parsedArgs.hash.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Tracking\TrackingController::click
* @see app/Http/Controllers/Tracking/TrackingController.php:41
* @route '/t/c/{hash}'
*/
click.get = (args: { hash: string | { hash: string } } | [hash: string | { hash: string } ] | string | { hash: string }, options?: RouteQueryOptions): RouteDefinition<'get'> => ({
    url: click.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\Tracking\TrackingController::click
* @see app/Http/Controllers/Tracking/TrackingController.php:41
* @route '/t/c/{hash}'
*/
click.head = (args: { hash: string | { hash: string } } | [hash: string | { hash: string } ] | string | { hash: string }, options?: RouteQueryOptions): RouteDefinition<'head'> => ({
    url: click.url(args, options),
    method: 'head',
})

/**
* @see \App\Http\Controllers\Tracking\TrackingController::click
* @see app/Http/Controllers/Tracking/TrackingController.php:41
* @route '/t/c/{hash}'
*/
const clickForm = (args: { hash: string | { hash: string } } | [hash: string | { hash: string } ] | string | { hash: string }, options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: click.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\Tracking\TrackingController::click
* @see app/Http/Controllers/Tracking/TrackingController.php:41
* @route '/t/c/{hash}'
*/
clickForm.get = (args: { hash: string | { hash: string } } | [hash: string | { hash: string } ] | string | { hash: string }, options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: click.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\Tracking\TrackingController::click
* @see app/Http/Controllers/Tracking/TrackingController.php:41
* @route '/t/c/{hash}'
*/
clickForm.head = (args: { hash: string | { hash: string } } | [hash: string | { hash: string } ] | string | { hash: string }, options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: click.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'HEAD',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'get',
})

click.form = clickForm

const tracking = {
    open: Object.assign(open, open),
    click: Object.assign(click, click),
}

export default tracking