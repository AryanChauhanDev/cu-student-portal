package com.aryan.custudentportal.rustpreview;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/** A filter never chooses or changes a value. Only a real option button (index supplied by this model) does. */
final class InlineChoices {
    static final int VISIBLE_LIMIT=8;
    final ArrayList<String> keys=new ArrayList<>(),labels=new ArrayList<>();
    int selected=-1;
    void add(String key,String label,String initial){
        if(keys.size()>=3000||key==null||key.isEmpty()||label==null)throw new IllegalArgumentException("invalid choice list");
        int index=keys.size();keys.add(key);labels.add(label);if(key.equals(initial))selected=index;
    }
    int matches(String filter,int[] first){
        if(first.length!=VISIBLE_LIMIT)throw new IllegalArgumentException("invalid display");
        String q=filter.trim().toLowerCase(Locale.ROOT);int n=0;
        for(int i=0;i<labels.size();++i)if(q.isEmpty()||labels.get(i).toLowerCase(Locale.ROOT).contains(q)){
            if(n<VISIBLE_LIMIT)first[n]=i;++n;
        }return n;
    }
    void chooseRendered(int index){if(index<0||index>=keys.size())throw new IllegalArgumentException("invalid option");selected=index;}
    String value(){return selected<0?"":keys.get(selected);}
    String displayed(){return selected<0?"Not selected":labels.get(selected);}
}
