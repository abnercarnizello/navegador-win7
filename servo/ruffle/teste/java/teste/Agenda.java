package teste; import java.util.*;
public class Agenda {
 public List<Item> buscar(List<Item> filtros, String medico, int n) {
  System.out.println("RECEBI "+filtros.getClass().getName()+" "+filtros.size()+" "+medico+" "+n);
  List<Item> r=new ArrayList<>();
  for (Object o: filtros){ Item f=(Item)o; System.out.println("ITEM "+f.getNome()+" "+f.getIdade()+" "+f.getQuando()+" par="+(f.getPar()==null?null:f.getPar().getNome())); }
  Item ant=null; for(int i=0;i<n;i++){ Item x=new Item(); x.setNome("Linha "+i+" ção"); x.setIdade(40+i); x.setQuando(new Date(1767225600000L)); x.setPar(ant); ant=x; r.add(x);} return r; }
 public void falhar(){ throw new RuntimeException("erro de proposito"); }
}
