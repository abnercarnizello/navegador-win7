package teste;
import org.eclipse.jetty.server.*; import org.eclipse.jetty.servlet.*;
public class Servidor { public static void main(String[] a) throws Exception {
 Server s=new Server(8798); ServletContextHandler c=new ServletContextHandler(ServletContextHandler.SESSIONS); c.setContextPath("/"); c.setResourceBase(a[0]);
 c.addEventListener(new flex.messaging.HttpFlexSession());
 ServletHolder h=new ServletHolder("mb",new flex.messaging.MessageBrokerServlet()); h.setInitParameter("services.configuration.file","/WEB-INF/flex/services-config.xml"); h.setInitOrder(1);
 c.addServlet(h,"/messagebroker/*"); c.addServlet(new ServletHolder("d",new DefaultServlet()),"/"); s.setHandler(c); s.start(); s.join(); } }
