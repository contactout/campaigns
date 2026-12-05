import { queryParams, type RouteQueryOptions, type RouteDefinition, type RouteFormDefinition, applyUrlDefaults } from './../../wayfinder'
import recipients from './recipients'
import steps from './steps'
/**
* @see \App\Http\Controllers\Campaigns\CampaignController::index
* @see app/Http/Controllers/Campaigns/CampaignController.php:50
* @route '/{current_team}/campaigns'
*/
export const index = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteDefinition<'get'> => ({
    url: index.url(args, options),
    method: 'get',
})

index.definition = {
    methods: ["get","head"],
    url: '/{current_team}/campaigns',
} satisfies RouteDefinition<["get","head"]>

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::index
* @see app/Http/Controllers/Campaigns/CampaignController.php:50
* @route '/{current_team}/campaigns'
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
* @see \App\Http\Controllers\Campaigns\CampaignController::index
* @see app/Http/Controllers/Campaigns/CampaignController.php:50
* @route '/{current_team}/campaigns'
*/
index.get = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteDefinition<'get'> => ({
    url: index.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::index
* @see app/Http/Controllers/Campaigns/CampaignController.php:50
* @route '/{current_team}/campaigns'
*/
index.head = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteDefinition<'head'> => ({
    url: index.url(args, options),
    method: 'head',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::index
* @see app/Http/Controllers/Campaigns/CampaignController.php:50
* @route '/{current_team}/campaigns'
*/
const indexForm = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: index.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::index
* @see app/Http/Controllers/Campaigns/CampaignController.php:50
* @route '/{current_team}/campaigns'
*/
indexForm.get = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: index.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::index
* @see app/Http/Controllers/Campaigns/CampaignController.php:50
* @route '/{current_team}/campaigns'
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
* @see \App\Http\Controllers\Campaigns\CampaignController::store
* @see app/Http/Controllers/Campaigns/CampaignController.php:97
* @route '/{current_team}/campaigns'
*/
export const store = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: store.url(args, options),
    method: 'post',
})

store.definition = {
    methods: ["post"],
    url: '/{current_team}/campaigns',
} satisfies RouteDefinition<["post"]>

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::store
* @see app/Http/Controllers/Campaigns/CampaignController.php:97
* @route '/{current_team}/campaigns'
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
* @see \App\Http\Controllers\Campaigns\CampaignController::store
* @see app/Http/Controllers/Campaigns/CampaignController.php:97
* @route '/{current_team}/campaigns'
*/
store.post = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: store.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::store
* @see app/Http/Controllers/Campaigns/CampaignController.php:97
* @route '/{current_team}/campaigns'
*/
const storeForm = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: store.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::store
* @see app/Http/Controllers/Campaigns/CampaignController.php:97
* @route '/{current_team}/campaigns'
*/
storeForm.post = (args: { current_team: string | { slug: string } } | [current_team: string | { slug: string } ] | string | { slug: string }, options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: store.url(args, options),
    method: 'post',
})

store.form = storeForm

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::show
* @see app/Http/Controllers/Campaigns/CampaignController.php:114
* @route '/{current_team}/campaigns/{campaign}'
*/
export const show = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'get'> => ({
    url: show.url(args, options),
    method: 'get',
})

show.definition = {
    methods: ["get","head"],
    url: '/{current_team}/campaigns/{campaign}',
} satisfies RouteDefinition<["get","head"]>

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::show
* @see app/Http/Controllers/Campaigns/CampaignController.php:114
* @route '/{current_team}/campaigns/{campaign}'
*/
show.url = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions) => {
    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
            campaign: args[1],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        current_team: typeof args.current_team === 'object'
        ? args.current_team.slug
        : args.current_team,
        campaign: typeof args.campaign === 'object'
        ? args.campaign.id
        : args.campaign,
    }

    return show.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{campaign}', parsedArgs.campaign.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::show
* @see app/Http/Controllers/Campaigns/CampaignController.php:114
* @route '/{current_team}/campaigns/{campaign}'
*/
show.get = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'get'> => ({
    url: show.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::show
* @see app/Http/Controllers/Campaigns/CampaignController.php:114
* @route '/{current_team}/campaigns/{campaign}'
*/
show.head = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'head'> => ({
    url: show.url(args, options),
    method: 'head',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::show
* @see app/Http/Controllers/Campaigns/CampaignController.php:114
* @route '/{current_team}/campaigns/{campaign}'
*/
const showForm = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: show.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::show
* @see app/Http/Controllers/Campaigns/CampaignController.php:114
* @route '/{current_team}/campaigns/{campaign}'
*/
showForm.get = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
    action: show.url(args, options),
    method: 'get',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::show
* @see app/Http/Controllers/Campaigns/CampaignController.php:114
* @route '/{current_team}/campaigns/{campaign}'
*/
showForm.head = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'get'> => ({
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
* @see \App\Http\Controllers\Campaigns\CampaignController::update
* @see app/Http/Controllers/Campaigns/CampaignController.php:303
* @route '/{current_team}/campaigns/{campaign}'
*/
export const update = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'patch'> => ({
    url: update.url(args, options),
    method: 'patch',
})

update.definition = {
    methods: ["patch"],
    url: '/{current_team}/campaigns/{campaign}',
} satisfies RouteDefinition<["patch"]>

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::update
* @see app/Http/Controllers/Campaigns/CampaignController.php:303
* @route '/{current_team}/campaigns/{campaign}'
*/
update.url = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions) => {
    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
            campaign: args[1],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        current_team: typeof args.current_team === 'object'
        ? args.current_team.slug
        : args.current_team,
        campaign: typeof args.campaign === 'object'
        ? args.campaign.id
        : args.campaign,
    }

    return update.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{campaign}', parsedArgs.campaign.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::update
* @see app/Http/Controllers/Campaigns/CampaignController.php:303
* @route '/{current_team}/campaigns/{campaign}'
*/
update.patch = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'patch'> => ({
    url: update.url(args, options),
    method: 'patch',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::update
* @see app/Http/Controllers/Campaigns/CampaignController.php:303
* @route '/{current_team}/campaigns/{campaign}'
*/
const updateForm = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: update.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'PATCH',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::update
* @see app/Http/Controllers/Campaigns/CampaignController.php:303
* @route '/{current_team}/campaigns/{campaign}'
*/
updateForm.patch = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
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
* @see \App\Http\Controllers\Campaigns\CampaignController::destroy
* @see app/Http/Controllers/Campaigns/CampaignController.php:322
* @route '/{current_team}/campaigns/{campaign}'
*/
export const destroy = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'delete'> => ({
    url: destroy.url(args, options),
    method: 'delete',
})

destroy.definition = {
    methods: ["delete"],
    url: '/{current_team}/campaigns/{campaign}',
} satisfies RouteDefinition<["delete"]>

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::destroy
* @see app/Http/Controllers/Campaigns/CampaignController.php:322
* @route '/{current_team}/campaigns/{campaign}'
*/
destroy.url = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions) => {
    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
            campaign: args[1],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        current_team: typeof args.current_team === 'object'
        ? args.current_team.slug
        : args.current_team,
        campaign: typeof args.campaign === 'object'
        ? args.campaign.id
        : args.campaign,
    }

    return destroy.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{campaign}', parsedArgs.campaign.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::destroy
* @see app/Http/Controllers/Campaigns/CampaignController.php:322
* @route '/{current_team}/campaigns/{campaign}'
*/
destroy.delete = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'delete'> => ({
    url: destroy.url(args, options),
    method: 'delete',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::destroy
* @see app/Http/Controllers/Campaigns/CampaignController.php:322
* @route '/{current_team}/campaigns/{campaign}'
*/
const destroyForm = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: destroy.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'DELETE',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::destroy
* @see app/Http/Controllers/Campaigns/CampaignController.php:322
* @route '/{current_team}/campaigns/{campaign}'
*/
destroyForm.delete = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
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
* @see \App\Http\Controllers\Campaigns\CampaignController::start
* @see app/Http/Controllers/Campaigns/CampaignController.php:338
* @route '/{current_team}/campaigns/{campaign}/start'
*/
export const start = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: start.url(args, options),
    method: 'post',
})

start.definition = {
    methods: ["post"],
    url: '/{current_team}/campaigns/{campaign}/start',
} satisfies RouteDefinition<["post"]>

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::start
* @see app/Http/Controllers/Campaigns/CampaignController.php:338
* @route '/{current_team}/campaigns/{campaign}/start'
*/
start.url = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions) => {
    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
            campaign: args[1],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        current_team: typeof args.current_team === 'object'
        ? args.current_team.slug
        : args.current_team,
        campaign: typeof args.campaign === 'object'
        ? args.campaign.id
        : args.campaign,
    }

    return start.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{campaign}', parsedArgs.campaign.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::start
* @see app/Http/Controllers/Campaigns/CampaignController.php:338
* @route '/{current_team}/campaigns/{campaign}/start'
*/
start.post = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: start.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::start
* @see app/Http/Controllers/Campaigns/CampaignController.php:338
* @route '/{current_team}/campaigns/{campaign}/start'
*/
const startForm = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: start.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::start
* @see app/Http/Controllers/Campaigns/CampaignController.php:338
* @route '/{current_team}/campaigns/{campaign}/start'
*/
startForm.post = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: start.url(args, options),
    method: 'post',
})

start.form = startForm

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::stop
* @see app/Http/Controllers/Campaigns/CampaignController.php:360
* @route '/{current_team}/campaigns/{campaign}/stop'
*/
export const stop = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: stop.url(args, options),
    method: 'post',
})

stop.definition = {
    methods: ["post"],
    url: '/{current_team}/campaigns/{campaign}/stop',
} satisfies RouteDefinition<["post"]>

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::stop
* @see app/Http/Controllers/Campaigns/CampaignController.php:360
* @route '/{current_team}/campaigns/{campaign}/stop'
*/
stop.url = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions) => {
    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
            campaign: args[1],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        current_team: typeof args.current_team === 'object'
        ? args.current_team.slug
        : args.current_team,
        campaign: typeof args.campaign === 'object'
        ? args.campaign.id
        : args.campaign,
    }

    return stop.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{campaign}', parsedArgs.campaign.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::stop
* @see app/Http/Controllers/Campaigns/CampaignController.php:360
* @route '/{current_team}/campaigns/{campaign}/stop'
*/
stop.post = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: stop.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::stop
* @see app/Http/Controllers/Campaigns/CampaignController.php:360
* @route '/{current_team}/campaigns/{campaign}/stop'
*/
const stopForm = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: stop.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::stop
* @see app/Http/Controllers/Campaigns/CampaignController.php:360
* @route '/{current_team}/campaigns/{campaign}/stop'
*/
stopForm.post = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: stop.url(args, options),
    method: 'post',
})

stop.form = stopForm

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::archive
* @see app/Http/Controllers/Campaigns/CampaignController.php:380
* @route '/{current_team}/campaigns/{campaign}/archive'
*/
export const archive = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: archive.url(args, options),
    method: 'post',
})

archive.definition = {
    methods: ["post"],
    url: '/{current_team}/campaigns/{campaign}/archive',
} satisfies RouteDefinition<["post"]>

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::archive
* @see app/Http/Controllers/Campaigns/CampaignController.php:380
* @route '/{current_team}/campaigns/{campaign}/archive'
*/
archive.url = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions) => {
    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
            campaign: args[1],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        current_team: typeof args.current_team === 'object'
        ? args.current_team.slug
        : args.current_team,
        campaign: typeof args.campaign === 'object'
        ? args.campaign.id
        : args.campaign,
    }

    return archive.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{campaign}', parsedArgs.campaign.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::archive
* @see app/Http/Controllers/Campaigns/CampaignController.php:380
* @route '/{current_team}/campaigns/{campaign}/archive'
*/
archive.post = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: archive.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::archive
* @see app/Http/Controllers/Campaigns/CampaignController.php:380
* @route '/{current_team}/campaigns/{campaign}/archive'
*/
const archiveForm = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: archive.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::archive
* @see app/Http/Controllers/Campaigns/CampaignController.php:380
* @route '/{current_team}/campaigns/{campaign}/archive'
*/
archiveForm.post = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: archive.url(args, options),
    method: 'post',
})

archive.form = archiveForm

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::duplicate
* @see app/Http/Controllers/Campaigns/CampaignController.php:396
* @route '/{current_team}/campaigns/{campaign}/duplicate'
*/
export const duplicate = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: duplicate.url(args, options),
    method: 'post',
})

duplicate.definition = {
    methods: ["post"],
    url: '/{current_team}/campaigns/{campaign}/duplicate',
} satisfies RouteDefinition<["post"]>

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::duplicate
* @see app/Http/Controllers/Campaigns/CampaignController.php:396
* @route '/{current_team}/campaigns/{campaign}/duplicate'
*/
duplicate.url = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions) => {
    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
            campaign: args[1],
        }
    }

    args = applyUrlDefaults(args)

    const parsedArgs = {
        current_team: typeof args.current_team === 'object'
        ? args.current_team.slug
        : args.current_team,
        campaign: typeof args.campaign === 'object'
        ? args.campaign.id
        : args.campaign,
    }

    return duplicate.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{campaign}', parsedArgs.campaign.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::duplicate
* @see app/Http/Controllers/Campaigns/CampaignController.php:396
* @route '/{current_team}/campaigns/{campaign}/duplicate'
*/
duplicate.post = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: duplicate.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::duplicate
* @see app/Http/Controllers/Campaigns/CampaignController.php:396
* @route '/{current_team}/campaigns/{campaign}/duplicate'
*/
const duplicateForm = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: duplicate.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignController::duplicate
* @see app/Http/Controllers/Campaigns/CampaignController.php:396
* @route '/{current_team}/campaigns/{campaign}/duplicate'
*/
duplicateForm.post = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: duplicate.url(args, options),
    method: 'post',
})

duplicate.form = duplicateForm

const campaigns = {
    index: Object.assign(index, index),
    store: Object.assign(store, store),
    show: Object.assign(show, show),
    update: Object.assign(update, update),
    destroy: Object.assign(destroy, destroy),
    start: Object.assign(start, start),
    stop: Object.assign(stop, stop),
    archive: Object.assign(archive, archive),
    duplicate: Object.assign(duplicate, duplicate),
    recipients: Object.assign(recipients, recipients),
    steps: Object.assign(steps, steps),
}

export default campaigns