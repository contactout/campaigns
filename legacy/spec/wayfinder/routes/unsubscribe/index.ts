import { queryParams, type RouteQueryOptions, type RouteDefinition, type RouteFormDefinition, applyUrlDefaults } from './../../wayfinder'
/**
* @see routes/tracking.php:23
* @route '/unsubscribe/done'
*/
export const done = (options?: RouteQueryOptions): RouteDefinition<'get'> => ({
    url: done.url(options),
    method: 'get',
})

done.definition = {
    methods: ["get","head"],
    url: '/unsubscribe/done',
} satisfies RouteDefinition<["get","head"]>

/**
* @see routes/tracking.php:23
* @route '/unsubscribe/done'
*/
done.url = (options?: RouteQueryOptions) => {
    return done.definition.url + queryParams(options)
}

/**
* @see routes/tracking.php:23
* @route '/unsubscribe/done'
*/
done.get = (options?: RouteQueryOptions): RouteDefinition<'get'> => ({
    url: done.url(options),
    method: 'get',
})

/**
* @see routes/tracking.php:23
* @route '/unsubscribe/done'
*/
done.head = (options?: RouteQueryOptions): RouteDefinition<'head'> => ({
    url: done.url(options),
    method: 'head',
})

/**
* @see routes/tracking.php:23
* @route '/unsubscribe/done'
*/
const doneForm = (options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: done.url(options),
    method: 'get',
})

/**
* @see routes/tracking.php:23
* @route '/unsubscribe/done'
*/
doneForm.get = (options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: done.url(options),
    method: 'get',
})

/**
* @see routes/tracking.php:23
* @route '/unsubscribe/done'
*/
doneForm.head = (options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: done.url({
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'HEAD',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'get',
})

done.form = doneForm

/**
* @see \App\Http\Controllers\UnsubscribeController::show
* @see app/Http/Controllers/UnsubscribeController.php:25
* @route '/unsubscribe/{recipient}'
*/
export const show = (args: { recipient: number | { id: number } } | [recipient: number | { id: number } ] | number | { id: number }, options?: RouteQueryOptions): RouteDefinition<'get'> => ({
    url: show.url(args, options),
    method: 'get',
})

show.definition = {
    methods: ["get","head"],
    url: '/unsubscribe/{recipient}',
} satisfies RouteDefinition<["get","head"]>

/**
* @see \App\Http\Controllers\UnsubscribeController::show
* @see app/Http/Controllers/UnsubscribeController.php:25
* @route '/unsubscribe/{recipient}'
*/
show.url = (args: { recipient: number | { id: number } } | [recipient: number | { id: number } ] | number | { id: number }, options?: RouteQueryOptions) => {
    if (typeof args === 'string' || typeof args === 'number') {
        args = { recipient: args }
    }

    if (typeof args === 'object' && !Array.isArray(args) && 'id' in args) {
        args = { recipient: args.id }
    }

    if (Array.isArray(args)) {
        args = {
            recipient: args[0],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        recipient: typeof args.recipient === 'object'
        ? args.recipient.id
        : args.recipient,
    }

    return show.definition.url
            .replace('{recipient}', parsedArgs.recipient.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\UnsubscribeController::show
* @see app/Http/Controllers/UnsubscribeController.php:25
* @route '/unsubscribe/{recipient}'
*/
show.get = (args: { recipient: number | { id: number } } | [recipient: number | { id: number } ] | number | { id: number }, options?: RouteQueryOptions): RouteDefinition<'get'> => ({
    url: show.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\UnsubscribeController::show
* @see app/Http/Controllers/UnsubscribeController.php:25
* @route '/unsubscribe/{recipient}'
*/
show.head = (args: { recipient: number | { id: number } } | [recipient: number | { id: number } ] | number | { id: number }, options?: RouteQueryOptions): RouteDefinition<'head'> => ({
    url: show.url(args, options),
    method: 'head',
})

/**
* @see \App\Http\Controllers\UnsubscribeController::show
* @see app/Http/Controllers/UnsubscribeController.php:25
* @route '/unsubscribe/{recipient}'
*/
const showForm = (args: { recipient: number | { id: number } } | [recipient: number | { id: number } ] | number | { id: number }, options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: show.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\UnsubscribeController::show
* @see app/Http/Controllers/UnsubscribeController.php:25
* @route '/unsubscribe/{recipient}'
*/
showForm.get = (args: { recipient: number | { id: number } } | [recipient: number | { id: number } ] | number | { id: number }, options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: show.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\UnsubscribeController::show
* @see app/Http/Controllers/UnsubscribeController.php:25
* @route '/unsubscribe/{recipient}'
*/
showForm.head = (args: { recipient: number | { id: number } } | [recipient: number | { id: number } ] | number | { id: number }, options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: show.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'HEAD',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'get',
})

show.form = showForm

/**
* @see \App\Http\Controllers\UnsubscribeController::store
* @see app/Http/Controllers/UnsubscribeController.php:38
* @route '/unsubscribe/{recipient}'
*/
export const store = (args: { recipient: number | { id: number } } | [recipient: number | { id: number } ] | number | { id: number }, options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: store.url(args, options),
    method: 'post',
})

store.definition = {
    methods: ["post"],
    url: '/unsubscribe/{recipient}',
} satisfies RouteDefinition<["post"]>

/**
* @see \App\Http\Controllers\UnsubscribeController::store
* @see app/Http/Controllers/UnsubscribeController.php:38
* @route '/unsubscribe/{recipient}'
*/
store.url = (args: { recipient: number | { id: number } } | [recipient: number | { id: number } ] | number | { id: number }, options?: RouteQueryOptions) => {
    if (typeof args === 'string' || typeof args === 'number') {
        args = { recipient: args }
    }

    if (typeof args === 'object' && !Array.isArray(args) && 'id' in args) {
        args = { recipient: args.id }
    }

    if (Array.isArray(args)) {
        args = {
            recipient: args[0],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        recipient: typeof args.recipient === 'object'
        ? args.recipient.id
        : args.recipient,
    }

    return store.definition.url
            .replace('{recipient}', parsedArgs.recipient.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\UnsubscribeController::store
* @see app/Http/Controllers/UnsubscribeController.php:38
* @route '/unsubscribe/{recipient}'
*/
store.post = (args: { recipient: number | { id: number } } | [recipient: number | { id: number } ] | number | { id: number }, options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: store.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\UnsubscribeController::store
* @see app/Http/Controllers/UnsubscribeController.php:38
* @route '/unsubscribe/{recipient}'
*/
const storeForm = (args: { recipient: number | { id: number } } | [recipient: number | { id: number } ] | number | { id: number }, options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: store.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\UnsubscribeController::store
* @see app/Http/Controllers/UnsubscribeController.php:38
* @route '/unsubscribe/{recipient}'
*/
storeForm.post = (args: { recipient: number | { id: number } } | [recipient: number | { id: number } ] | number | { id: number }, options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: store.url(args, options),
    method: 'post',
})

store.form = storeForm

const unsubscribe = {
    done: Object.assign(done, done),
    show: Object.assign(show, show),
    store: Object.assign(store, store),
}

export default unsubscribe