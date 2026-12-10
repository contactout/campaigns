import ContactController from './ContactController'
import ContactImportController from './ContactImportController'
import ContactFieldController from './ContactFieldController'
import ContactListController from './ContactListController'

const Contacts = {
    ContactController: Object.assign(ContactController, ContactController),
    ContactImportController: Object.assign(ContactImportController, ContactImportController),
    ContactFieldController: Object.assign(ContactFieldController, ContactFieldController),
    ContactListController: Object.assign(ContactListController, ContactListController),
}

export default Contacts