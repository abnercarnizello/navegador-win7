# Teste do AMF3 contra um servidor de verdade

`as/` é uma tela em ActionScript 3 que manda as mesmas mensagens do `RemoteObject` do Flex (ping, chamada com `ArrayCollection`, erro). `java/` é um servidor Jetty com o Apache Flex BlazeDS 4.8.0. Os nomes são inventados.

```
mvn dependency:copy-dependencies -DoutputDirectory=lib
javac -cp 'lib/*' -d cls java/teste/*.java
cp <obra do flash.sh>/teste/Main.swf www/
java -cp 'cls:lib/*' teste.Servidor www
```

Abra http://127.0.0.1:8798/index.html no motor. Tem de aparecer `itens=4` e, na última linha, `ERRO [object ErrorMessage] true Server.Processing`.
