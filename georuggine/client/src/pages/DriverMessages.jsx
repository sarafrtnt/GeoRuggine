import DashboardLayout from "../components/DashboardLayout";
import MessagePanel from "../components/MessagePanel";


function DriverMessages() {

  return (
    <DashboardLayout
      title="Messaggi"
      role="DRIVER"
    >

      <MessagePanel />

    </DashboardLayout>
  );
}


export default DriverMessages;