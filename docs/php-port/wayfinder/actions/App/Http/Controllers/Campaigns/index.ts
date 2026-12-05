import CampaignController from './CampaignController'
import CampaignRecipientController from './CampaignRecipientController'
import CampaignStepController from './CampaignStepController'

const Campaigns = {
    CampaignController: Object.assign(CampaignController, CampaignController),
    CampaignRecipientController: Object.assign(CampaignRecipientController, CampaignRecipientController),
    CampaignStepController: Object.assign(CampaignStepController, CampaignStepController),
}

export default Campaigns