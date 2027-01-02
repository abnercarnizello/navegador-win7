package {
import flash.display.*; import flash.text.*; import flash.net.*; import flash.events.*; import flash.utils.*;
public class Main extends Sprite {
  private var t:TextField; private var nc:NetConnection; private var dsid:String="nil";
  public function Main(){
    t=new TextField(); t.width=540; t.height=390; t.multiline=true; t.wordWrap=true; addChild(t);
    registerClassAlias("flex.messaging.messages.CommandMessage",CommandMessage);
    registerClassAlias("flex.messaging.messages.RemotingMessage",RemotingMessage);
    registerClassAlias("flex.messaging.messages.AcknowledgeMessage",AcknowledgeMessage);
    registerClassAlias("DSK",AcknowledgeMessageExt);
    registerClassAlias("flex.messaging.messages.ErrorMessage",ErrorMessage);
    registerClassAlias("flex.messaging.io.ArrayCollection",ArrayCollection);
    registerClassAlias("teste.Item",Item);
    nc=new NetConnection(); nc.objectEncoding=ObjectEncoding.AMF3;
    nc.addEventListener(NetStatusEvent.NET_STATUS,function(e:NetStatusEvent):void{d("STATUS "+e.info.code+" "+e.info.description)});
    nc.connect("http://127.0.0.1:8798/messagebroker/amf");
    var c:CommandMessage=new CommandMessage(); c.operation=5; c.headers={DSMessagingVersion:1,DSId:"nil"}; c.body={}; c.messageId="A-1";
    nc.call(null,new Responder(ping,erro),c); d("enviado ping");
  }
  private function d(s:String):void{ t.appendText(s+"\n"); trace(s); }
  private function erro(o:Object):void{ d("ERRO "+o+" "+(o is ErrorMessage)+" "+o.faultCode+" "+o.faultString); }
  private function ping(o:Object):void{ d("PING "+(o is AcknowledgeMessage)+" corr="+o.correlationId+" v="+o.headers.DSMessagingVersion); dsid=o.headers.DSId;
    var a:Item=new Item(); a.nome="João"; a.idade=70; a.quando=new Date(1767225600000); var b:Item=new Item(); b.nome="Ana"; b.idade=51; b.par=a; b.quando=a.quando;
    var r:RemotingMessage=new RemotingMessage(); r.destination="agenda"; r.operation="buscar"; r.messageId="A-2"; r.headers={DSId:dsid,DSEndpoint:"amf"};
    r.body=[new ArrayCollection([a,b,a]),"Dra. Teste",4];
    nc.call(null,new Responder(lista,erro),r); }
  private function lista(o:Object):void{ d("LISTA ext="+(o is AcknowledgeMessageExt)+" corr="+o.correlationId+" id="+o.messageId+" cli="+o.clientId+" ts="+o.timestamp);
    var c:ArrayCollection=o.body as ArrayCollection; d("itens="+(c?c.source.length:"nulo"));
    for each(var i:* in c.source) d(" "+(i is Item)+" "+i.nome+" "+i.idade+" "+(i.quando is Date?i.quando.time:"?")+" par="+(i.par?i.par.nome:"-")+" mesmo="+(c.source.indexOf(i.par)));
    var r:RemotingMessage=new RemotingMessage(); r.destination="agenda"; r.operation="falhar"; r.messageId="A-3"; r.headers={DSId:dsid}; r.body=[]; nc.call(null,new Responder(lista,erro),r); }
}
}
