import DashboardLayout from "../components/DashboardLayout";
import MessagePanel from "../components/MessagePanel";


function AdminMessages() {

  return (
    <DashboardLayout
      title="Messaggi"
      role="ADMIN"
    >

      <MessagePanel />

    </DashboardLayout>
  );
}


export default AdminMessages;