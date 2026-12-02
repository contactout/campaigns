import { queryParams, type RouteQueryOptions, type RouteDefinition, type RouteFormDefinition, applyUrlDefaults } from './../../../../../wayfinder'
/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::index
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:32
* @route '/{current_team}/mailer-connections'
*/
export const index = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteDefinition<'get'> => ({
    url: index.url(args, options),
    method: 'get',
})

index.definition = {
    methods: ["get","head"],
    url: '/{current_team}/mailer-connections',
} satisfies RouteDefinition<["get","head"]>

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::index
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:32
* @route '/{current_team}/mailer-connections'
*/
index.url = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions) => {
    if (typeof args === 'string' || typeof args === 'number') {
        args = { current_team: args }
    }

    if (typeof args === 'object' && !Array.isArray(args) && 'slug' in args) {
        args = { current_team: args.slug }
    }

    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        current_team: typeof args.current_team === 'object'
        ? args.current_team.slug
        : args.current_team,
    }

    return index.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::index
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:32
* @route '/{current_team}/mailer-connections'
*/
index.get = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteDefinition<'get'> => ({
    url: index.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::index
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:32
* @route '/{current_team}/mailer-connections'
*/
index.head = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteDefinition<'head'> => ({
    url: index.url(args, options),
    method: 'head',
})

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::index
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:32
* @route '/{current_team}/mailer-connections'
*/
const indexForm = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: index.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::index
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:32
* @route '/{current_team}/mailer-connections'
*/
indexForm.get = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: index.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::index
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:32
* @route '/{current_team}/mailer-connections'
*/
indexForm.head = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: index.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'HEAD',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'get',
})

index.form = indexForm

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::store
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:84
* @route '/{current_team}/mailer-connections'
*/
export const store = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: store.url(args, options),
    method: 'post',
})

store.definition = {
    methods: ["post"],
    url: '/{current_team}/mailer-connections',
} satisfies RouteDefinition<["post"]>

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::store
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:84
* @route '/{current_team}/mailer-connections'
*/
store.url = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions) => {
    if (typeof args === 'string' || typeof args === 'number') {
        args = { current_team: args }
    }

    if (typeof args === 'object' && !Array.isArray(args) && 'slug' in args) {
        args = { current_team: args.slug }
    }

    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        current_team: typeof args.current_team === 'object'
        ? args.current_team.slug
        : args.current_team,
    }

    return store.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::store
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:84
* @route '/{current_team}/mailer-connections'
*/
store.post = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: store.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::store
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:84
* @route '/{current_team}/mailer-connections'
*/
const storeForm = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: store.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::store
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:84
* @route '/{current_team}/mailer-connections'
*/
storeForm.post = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: store.url(args, options),
    method: 'post',
})

store.form = storeForm

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::update
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:105
* @route '/{current_team}/mailer-connections/{mailerConnection}'
*/
export const update = (args: { current_team: string | { slug: string }, mailerConnection: number | { id: number } } | [current_team: string | { slug: string }, mailerConnection: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'patch'> => ({
    url: update.url(args, options),
    method: 'patch',
})

update.definition = {
    methods: ["patch"],
    url: '/{current_team}/mailer-connections/{mailerConnection}',
} satisfies RouteDefinition<["patch"]>

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::update
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:105
* @route '/{current_team}/mailer-connections/{mailerConnection}'
*/
update.url = (args: { current_team: string | { slug: string }, mailerConnection: number | { id: number } } | [current_team: string | { slug: string }, mailerConnection: number | { id: number } ], options?: RouteQueryOptions) => {
    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
            mailerConnection: args[1],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        current_team: typeof args.current_team === 'object'
        ? args.current_team.slug
        : args.current_team,
        mailerConnection: typeof args.mailerConnection === 'object'
        ? args.mailerConnection.id
        : args.mailerConnection,
    }

    return update.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{mailerConnection}', parsedArgs.mailerConnection.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::update
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:105
* @route '/{current_team}/mailer-connections/{mailerConnection}'
*/
update.patch = (args: { current_team: string | { slug: string }, mailerConnection: number | { id: number } } | [current_team: string | { slug: string }, mailerConnection: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'patch'> => ({
    url: update.url(args, options),
    method: 'patch',
})

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::update
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:105
* @route '/{current_team}/mailer-connections/{mailerConnection}'
*/
const updateForm = (args: { current_team: string | { slug: string }, mailerConnection: number | { id: number } } | [current_team: string | { slug: string }, mailerConnection: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: update.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'PATCH',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::update
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:105
* @route '/{current_team}/mailer-connections/{mailerConnection}'
*/
updateForm.patch = (args: { current_team: string | { slug: string }, mailerConnection: number | { id: number } } | [current_team: string | { slug: string }, mailerConnection: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: update.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'PATCH',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

update.form = updateForm

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::destroy
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:146
* @route '/{current_team}/mailer-connections/{mailerConnection}'
*/
export const destroy = (args: { current_team: string | { slug: string }, mailerConnection: number | { id: number } } | [current_team: string | { slug: string }, mailerConnection: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'delete'> => ({
    url: destroy.url(args, options),
    method: 'delete',
})

destroy.definition = {
    methods: ["delete"],
    url: '/{current_team}/mailer-connections/{mailerConnection}',
} satisfies RouteDefinition<["delete"]>

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::destroy
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:146
* @route '/{current_team}/mailer-connections/{mailerConnection}'
*/
destroy.url = (args: { current_team: string | { slug: string }, mailerConnection: number | { id: number } } | [current_team: string | { slug: string }, mailerConnection: number | { id: number } ], options?: RouteQueryOptions) => {
    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
            mailerConnection: args[1],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        current_team: typeof args.current_team === 'object'
        ? args.current_team.slug
        : args.current_team,
        mailerConnection: typeof args.mailerConnection === 'object'
        ? args.mailerConnection.id
        : args.mailerConnection,
    }

    return destroy.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{mailerConnection}', parsedArgs.mailerConnection.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::destroy
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:146
* @route '/{current_team}/mailer-connections/{mailerConnection}'
*/
destroy.delete = (args: { current_team: string | { slug: string }, mailerConnection: number | { id: number } } | [current_team: string | { slug: string }, mailerConnection: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'delete'> => ({
    url: destroy.url(args, options),
    method: 'delete',
})

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::destroy
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:146
* @route '/{current_team}/mailer-connections/{mailerConnection}'
*/
const destroyForm = (args: { current_team: string | { slug: string }, mailerConnection: number | { id: number } } | [current_team: string | { slug: string }, mailerConnection: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: destroy.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'DELETE',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::destroy
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:146
* @route '/{current_team}/mailer-connections/{mailerConnection}'
*/
destroyForm.delete = (args: { current_team: string | { slug: string }, mailerConnection: number | { id: number } } | [current_team: string | { slug: string }, mailerConnection: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: destroy.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'DELETE',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

destroy.form = destroyForm

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::verify
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:162
* @route '/{current_team}/mailer-connections/{mailerConnection}/verify'
*/
export const verify = (args: { current_team: string | { slug: string }, mailerConnection: number | { id: number } } | [current_team: string | { slug: string }, mailerConnection: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: verify.url(args, options),
    method: 'post',
})

verify.definition = {
    methods: ["post"],
    url: '/{current_team}/mailer-connections/{mailerConnection}/verify',
} satisfies RouteDefinition<["post"]>

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::verify
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:162
* @route '/{current_team}/mailer-connections/{mailerConnection}/verify'
*/
verify.url = (args: { current_team: string | { slug: string }, mailerConnection: number | { id: number } } | [current_team: string | { slug: string }, mailerConnection: number | { id: number } ], options?: RouteQueryOptions) => {
    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
            mailerConnection: args[1],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        current_team: typeof args.current_team === 'object'
        ? args.current_team.slug
        : args.current_team,
        mailerConnection: typeof args.mailerConnection === 'object'
        ? args.mailerConnection.id
        : args.mailerConnection,
    }

    return verify.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{mailerConnection}', parsedArgs.mailerConnection.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::verify
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:162
* @route '/{current_team}/mailer-connections/{mailerConnection}/verify'
*/
verify.post = (args: { current_team: string | { slug: string }, mailerConnection: number | { id: number } } | [current_team: string | { slug: string }, mailerConnection: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: verify.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::verify
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:162
* @route '/{current_team}/mailer-connections/{mailerConnection}/verify'
*/
const verifyForm = (args: { current_team: string | { slug: string }, mailerConnection: number | { id: number } } | [current_team: string | { slug: string }, mailerConnection: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: verify.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::verify
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:162
* @route '/{current_team}/mailer-connections/{mailerConnection}/verify'
*/
verifyForm.post = (args: { current_team: string | { slug: string }, mailerConnection: number | { id: number } } | [current_team: string | { slug: string }, mailerConnection: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: verify.url(args, options),
    method: 'post',
})

verify.form = verifyForm

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::updateSignature
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:128
* @route '/{current_team}/mailer-connections/{mailerConnection}/signature'
*/
export const updateSignature = (args: { current_team: string | { slug: string }, mailerConnection: number | { id: number } } | [current_team: string | { slug: string }, mailerConnection: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'put'> => ({
    url: updateSignature.url(args, options),
    method: 'put',
})

updateSignature.definition = {
    methods: ["put"],
    url: '/{current_team}/mailer-connections/{mailerConnection}/signature',
} satisfies RouteDefinition<["put"]>

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::updateSignature
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:128
* @route '/{current_team}/mailer-connections/{mailerConnection}/signature'
*/
updateSignature.url = (args: { current_team: string | { slug: string }, mailerConnection: number | { id: number } } | [current_team: string | { slug: string }, mailerConnection: number | { id: number } ], options?: RouteQueryOptions) => {
    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
            mailerConnection: args[1],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        current_team: typeof args.current_team === 'object'
        ? args.current_team.slug
        : args.current_team,
        mailerConnection: typeof args.mailerConnection === 'object'
        ? args.mailerConnection.id
        : args.mailerConnection,
    }

    return updateSignature.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{mailerConnection}', parsedArgs.mailerConnection.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::updateSignature
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:128
* @route '/{current_team}/mailer-connections/{mailerConnection}/signature'
*/
updateSignature.put = (args: { current_team: string | { slug: string }, mailerConnection: number | { id: number } } | [current_team: string | { slug: string }, mailerConnection: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'put'> => ({
    url: updateSignature.url(args, options),
    method: 'put',
})

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::updateSignature
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:128
* @route '/{current_team}/mailer-connections/{mailerConnection}/signature'
*/
const updateSignatureForm = (args: { current_team: string | { slug: string }, mailerConnection: number | { id: number } } | [current_team: string | { slug: string }, mailerConnection: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: updateSignature.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'PUT',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

/**
* @see \App\Http\Controllers\MailerConnections\MailerConnectionController::updateSignature
* @see app/Http/Controllers/MailerConnections/MailerConnectionController.php:128
* @route '/{current_team}/mailer-connections/{mailerConnection}/signature'
*/
updateSignatureForm.put = (args: { current_team: string | { slug: string }, mailerConnection: number | { id: number } } | [current_team: string | { slug: string }, mailerConnection: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: updateSignature.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'PUT',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

updateSignature.form = updateSignatureForm

const MailerConnectionController = { index, store, update, destroy, verify, updateSignature }

export default MailerConnectionController