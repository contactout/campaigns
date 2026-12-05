import DashboardController from './DashboardController'
import Contacts from './Contacts'
import Campaigns from './Campaigns'
import Templates from './Templates'
import MailerConnections from './MailerConnections'
import Teams from './Teams'
import Settings from './Settings'
import Tracking from './Tracking'
import UnsubscribeController from './UnsubscribeController'

const Controllers = {
    DashboardController: Object.assign(DashboardController, DashboardController),
    Contacts: Object.assign(Contacts, Contacts),
    Campaigns: Object.assign(Campaigns, Campaigns),
    Templates: Object.assign(Templates, Templates),
    MailerConnections: Object.assign(MailerConnections, MailerConnections),
    Teams: Object.assign(Teams, Teams),
    Settings: Object.assign(Settings, Settings),
    Tracking: Object.assign(Tracking, Tracking),
    UnsubscribeController: Object.assign(UnsubscribeController, UnsubscribeController),
}

export default Controllers