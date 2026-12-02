import { queryParams, type RouteQueryOptions, type RouteDefinition, type RouteFormDefinition, applyUrlDefaults } from './../../../wayfinder'
/**
* @see \App\Http\Controllers\Campaigns\CampaignStepController::store
* @see app/Http/Controllers/Campaigns/CampaignStepController.php:24
* @route '/{current_team}/campaigns/{campaign}/steps'
*/
export const store = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: store.url(args, options),
    method: 'post',
})

store.definition = {
    methods: ["post"],
    url: '/{current_team}/campaigns/{campaign}/steps',
} satisfies RouteDefinition<["post"]>

/**
* @see \App\Http\Controllers\Campaigns\CampaignStepController::store
* @see app/Http/Controllers/Campaigns/CampaignStepController.php:24
* @route '/{current_team}/campaigns/{campaign}/steps'
*/
store.url = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions) => {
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

    return store.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{campaign}', parsedArgs.campaign.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Campaigns\CampaignStepController::store
* @see app/Http/Controllers/Campaigns/CampaignStepController.php:24
* @route '/{current_team}/campaigns/{campaign}/steps'
*/
store.post = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: store.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignStepController::store
* @see app/Http/Controllers/Campaigns/CampaignStepController.php:24
* @route '/{current_team}/campaigns/{campaign}/steps'
*/
const storeForm = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: store.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignStepController::store
* @see app/Http/Controllers/Campaigns/CampaignStepController.php:24
* @route '/{current_team}/campaigns/{campaign}/steps'
*/
storeForm.post = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: store.url(args, options),
    method: 'post',
})

store.form = storeForm

/**
* @see \App\Http\Controllers\Campaigns\CampaignStepController::update
* @see app/Http/Controllers/Campaigns/CampaignStepController.php:44
* @route '/{current_team}/campaigns/{campaign}/steps/{step}'
*/
export const update = (args: { current_team: string | { slug: string }, campaign: number | { id: number }, step: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number }, step: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'patch'> => ({
    url: update.url(args, options),
    method: 'patch',
})

update.definition = {
    methods: ["patch"],
    url: '/{current_team}/campaigns/{campaign}/steps/{step}',
} satisfies RouteDefinition<["patch"]>

/**
* @see \App\Http\Controllers\Campaigns\CampaignStepController::update
* @see app/Http/Controllers/Campaigns/CampaignStepController.php:44
* @route '/{current_team}/campaigns/{campaign}/steps/{step}'
*/
update.url = (args: { current_team: string | { slug: string }, campaign: number | { id: number }, step: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number }, step: number | { id: number } ], options?: RouteQueryOptions) => {
    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
            campaign: args[1],
            step: args[2],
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
        step: typeof args.step === 'object'
        ? args.step.id
        : args.step,
    }

    return update.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{campaign}', parsedArgs.campaign.toString())
            .replace('{step}', parsedArgs.step.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Campaigns\CampaignStepController::update
* @see app/Http/Controllers/Campaigns/CampaignStepController.php:44
* @route '/{current_team}/campaigns/{campaign}/steps/{step}'
*/
update.patch = (args: { current_team: string | { slug: string }, campaign: number | { id: number }, step: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number }, step: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'patch'> => ({
    url: update.url(args, options),
    method: 'patch',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignStepController::update
* @see app/Http/Controllers/Campaigns/CampaignStepController.php:44
* @route '/{current_team}/campaigns/{campaign}/steps/{step}'
*/
const updateForm = (args: { current_team: string | { slug: string }, campaign: number | { id: number }, step: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number }, step: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: update.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'PATCH',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignStepController::update
* @see app/Http/Controllers/Campaigns/CampaignStepController.php:44
* @route '/{current_team}/campaigns/{campaign}/steps/{step}'
*/
updateForm.patch = (args: { current_team: string | { slug: string }, campaign: number | { id: number }, step: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number }, step: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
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
* @see \App\Http\Controllers\Campaigns\CampaignStepController::destroy
* @see app/Http/Controllers/Campaigns/CampaignStepController.php:65
* @route '/{current_team}/campaigns/{campaign}/steps/{step}'
*/
export const destroy = (args: { current_team: string | { slug: string }, campaign: number | { id: number }, step: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number }, step: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'delete'> => ({
    url: destroy.url(args, options),
    method: 'delete',
})

destroy.definition = {
    methods: ["delete"],
    url: '/{current_team}/campaigns/{campaign}/steps/{step}',
} satisfies RouteDefinition<["delete"]>

/**
* @see \App\Http\Controllers\Campaigns\CampaignStepController::destroy
* @see app/Http/Controllers/Campaigns/CampaignStepController.php:65
* @route '/{current_team}/campaigns/{campaign}/steps/{step}'
*/
destroy.url = (args: { current_team: string | { slug: string }, campaign: number | { id: number }, step: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number }, step: number | { id: number } ], options?: RouteQueryOptions) => {
    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
            campaign: args[1],
            step: args[2],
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
        step: typeof args.step === 'object'
        ? args.step.id
        : args.step,
    }

    return destroy.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{campaign}', parsedArgs.campaign.toString())
            .replace('{step}', parsedArgs.step.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Campaigns\CampaignStepController::destroy
* @see app/Http/Controllers/Campaigns/CampaignStepController.php:65
* @route '/{current_team}/campaigns/{campaign}/steps/{step}'
*/
destroy.delete = (args: { current_team: string | { slug: string }, campaign: number | { id: number }, step: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number }, step: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'delete'> => ({
    url: destroy.url(args, options),
    method: 'delete',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignStepController::destroy
* @see app/Http/Controllers/Campaigns/CampaignStepController.php:65
* @route '/{current_team}/campaigns/{campaign}/steps/{step}'
*/
const destroyForm = (args: { current_team: string | { slug: string }, campaign: number | { id: number }, step: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number }, step: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: destroy.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'DELETE',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignStepController::destroy
* @see app/Http/Controllers/Campaigns/CampaignStepController.php:65
* @route '/{current_team}/campaigns/{campaign}/steps/{step}'
*/
destroyForm.delete = (args: { current_team: string | { slug: string }, campaign: number | { id: number }, step: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number }, step: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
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
* @see \App\Http\Controllers\Campaigns\CampaignStepController::reorder
* @see app/Http/Controllers/Campaigns/CampaignStepController.php:82
* @route '/{current_team}/campaigns/{campaign}/steps/reorder'
*/
export const reorder = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: reorder.url(args, options),
    method: 'post',
})

reorder.definition = {
    methods: ["post"],
    url: '/{current_team}/campaigns/{campaign}/steps/reorder',
} satisfies RouteDefinition<["post"]>

/**
* @see \App\Http\Controllers\Campaigns\CampaignStepController::reorder
* @see app/Http/Controllers/Campaigns/CampaignStepController.php:82
* @route '/{current_team}/campaigns/{campaign}/steps/reorder'
*/
reorder.url = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions) => {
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

    return reorder.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{campaign}', parsedArgs.campaign.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Campaigns\CampaignStepController::reorder
* @see app/Http/Controllers/Campaigns/CampaignStepController.php:82
* @route '/{current_team}/campaigns/{campaign}/steps/reorder'
*/
reorder.post = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: reorder.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignStepController::reorder
* @see app/Http/Controllers/Campaigns/CampaignStepController.php:82
* @route '/{current_team}/campaigns/{campaign}/steps/reorder'
*/
const reorderForm = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: reorder.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignStepController::reorder
* @see app/Http/Controllers/Campaigns/CampaignStepController.php:82
* @route '/{current_team}/campaigns/{campaign}/steps/reorder'
*/
reorderForm.post = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: reorder.url(args, options),
    method: 'post',
})

reorder.form = reorderForm

const steps = {
    store: Object.assign(store, store),
    update: Object.assign(update, update),
    destroy: Object.assign(destroy, destroy),
    reorder: Object.assign(reorder, reorder),
}

export default steps