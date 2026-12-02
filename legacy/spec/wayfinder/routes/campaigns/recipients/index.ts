import { queryParams, type RouteQueryOptions, type RouteDefinition, type RouteFormDefinition, applyUrlDefaults } from './../../../wayfinder'
/**
* @see \App\Http\Controllers\Campaigns\CampaignRecipientController::store
* @see app/Http/Controllers/Campaigns/CampaignRecipientController.php:23
* @route '/{current_team}/campaigns/{campaign}/recipients'
*/
export const store = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: store.url(args, options),
    method: 'post',
})

store.definition = {
    methods: ["post"],
    url: '/{current_team}/campaigns/{campaign}/recipients',
} satisfies RouteDefinition<["post"]>

/**
* @see \App\Http\Controllers\Campaigns\CampaignRecipientController::store
* @see app/Http/Controllers/Campaigns/CampaignRecipientController.php:23
* @route '/{current_team}/campaigns/{campaign}/recipients'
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
* @see \App\Http\Controllers\Campaigns\CampaignRecipientController::store
* @see app/Http/Controllers/Campaigns/CampaignRecipientController.php:23
* @route '/{current_team}/campaigns/{campaign}/recipients'
*/
store.post = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: store.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignRecipientController::store
* @see app/Http/Controllers/Campaigns/CampaignRecipientController.php:23
* @route '/{current_team}/campaigns/{campaign}/recipients'
*/
const storeForm = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: store.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignRecipientController::store
* @see app/Http/Controllers/Campaigns/CampaignRecipientController.php:23
* @route '/{current_team}/campaigns/{campaign}/recipients'
*/
storeForm.post = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: store.url(args, options),
    method: 'post',
})

store.form = storeForm

/**
* @see \App\Http\Controllers\Campaigns\CampaignRecipientController::bulkDestroy
* @see app/Http/Controllers/Campaigns/CampaignRecipientController.php:74
* @route '/{current_team}/campaigns/{campaign}/recipients/bulk-destroy'
*/
export const bulkDestroy = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: bulkDestroy.url(args, options),
    method: 'post',
})

bulkDestroy.definition = {
    methods: ["post"],
    url: '/{current_team}/campaigns/{campaign}/recipients/bulk-destroy',
} satisfies RouteDefinition<["post"]>

/**
* @see \App\Http\Controllers\Campaigns\CampaignRecipientController::bulkDestroy
* @see app/Http/Controllers/Campaigns/CampaignRecipientController.php:74
* @route '/{current_team}/campaigns/{campaign}/recipients/bulk-destroy'
*/
bulkDestroy.url = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions) => {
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

    return bulkDestroy.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{campaign}', parsedArgs.campaign.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Campaigns\CampaignRecipientController::bulkDestroy
* @see app/Http/Controllers/Campaigns/CampaignRecipientController.php:74
* @route '/{current_team}/campaigns/{campaign}/recipients/bulk-destroy'
*/
bulkDestroy.post = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'post'> => ({
    url: bulkDestroy.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignRecipientController::bulkDestroy
* @see app/Http/Controllers/Campaigns/CampaignRecipientController.php:74
* @route '/{current_team}/campaigns/{campaign}/recipients/bulk-destroy'
*/
const bulkDestroyForm = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: bulkDestroy.url(args, options),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignRecipientController::bulkDestroy
* @see app/Http/Controllers/Campaigns/CampaignRecipientController.php:74
* @route '/{current_team}/campaigns/{campaign}/recipients/bulk-destroy'
*/
bulkDestroyForm.post = (args: { current_team: string | { slug: string }, campaign: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: bulkDestroy.url(args, options),
    method: 'post',
})

bulkDestroy.form = bulkDestroyForm

/**
* @see \App\Http\Controllers\Campaigns\CampaignRecipientController::destroy
* @see app/Http/Controllers/Campaigns/CampaignRecipientController.php:57
* @route '/{current_team}/campaigns/{campaign}/recipients/{recipient}'
*/
export const destroy = (args: { current_team: string | { slug: string }, campaign: number | { id: number }, recipient: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number }, recipient: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'delete'> => ({
    url: destroy.url(args, options),
    method: 'delete',
})

destroy.definition = {
    methods: ["delete"],
    url: '/{current_team}/campaigns/{campaign}/recipients/{recipient}',
} satisfies RouteDefinition<["delete"]>

/**
* @see \App\Http\Controllers\Campaigns\CampaignRecipientController::destroy
* @see app/Http/Controllers/Campaigns/CampaignRecipientController.php:57
* @route '/{current_team}/campaigns/{campaign}/recipients/{recipient}'
*/
destroy.url = (args: { current_team: string | { slug: string }, campaign: number | { id: number }, recipient: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number }, recipient: number | { id: number } ], options?: RouteQueryOptions) => {
    if (Array.isArray(args)) {
        args = {
            current_team: args[0],
            campaign: args[1],
            recipient: args[2],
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
        recipient: typeof args.recipient === 'object'
        ? args.recipient.id
        : args.recipient,
    }

    return destroy.definition.url
            .replace('{current_team}', parsedArgs.current_team.toString())
            .replace('{campaign}', parsedArgs.campaign.toString())
            .replace('{recipient}', parsedArgs.recipient.toString())
            .replace(/\/+$/, '') + queryParams(options)
}

/**
* @see \App\Http\Controllers\Campaigns\CampaignRecipientController::destroy
* @see app/Http/Controllers/Campaigns/CampaignRecipientController.php:57
* @route '/{current_team}/campaigns/{campaign}/recipients/{recipient}'
*/
destroy.delete = (args: { current_team: string | { slug: string }, campaign: number | { id: number }, recipient: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number }, recipient: number | { id: number } ], options?: RouteQueryOptions): RouteDefinition<'delete'> => ({
    url: destroy.url(args, options),
    method: 'delete',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignRecipientController::destroy
* @see app/Http/Controllers/Campaigns/CampaignRecipientController.php:57
* @route '/{current_team}/campaigns/{campaign}/recipients/{recipient}'
*/
const destroyForm = (args: { current_team: string | { slug: string }, campaign: number | { id: number }, recipient: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number }, recipient: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: destroy.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'DELETE',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

/**
* @see \App\Http\Controllers\Campaigns\CampaignRecipientController::destroy
* @see app/Http/Controllers/Campaigns/CampaignRecipientController.php:57
* @route '/{current_team}/campaigns/{campaign}/recipients/{recipient}'
*/
destroyForm.delete = (args: { current_team: string | { slug: string }, campaign: number | { id: number }, recipient: number | { id: number } } | [current_team: string | { slug: string }, campaign: number | { id: number }, recipient: number | { id: number } ], options?: RouteQueryOptions): RouteFormDefinition<'post'> => ({
    action: destroy.url(args, {
        [options?.mergeQuery ? 'mergeQuery' : 'query']: {
            _method: 'DELETE',
            ...(options?.query ?? options?.mergeQuery ?? {}),
        }
    }),
    method: 'post',
})

destroy.form = destroyForm

const recipients = {
    store: Object.assign(store, store),
    bulkDestroy: Object.assign(bulkDestroy, bulkDestroy),
    destroy: Object.assign(destroy, destroy),
}

export default recipients