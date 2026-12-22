# Reading skeletons and animations out of glTF files, for the bake tools.
package Rig;
use strict; use warnings;
use JSON::PP;
use Exporter 'import';
our @EXPORT=qw(load acc clip qn qm qi qv qa add samp locals globals between mix smooth aim turned covered);
sub load{ my $p=shift; local $/; open my $f,'<:raw',$p or die "$p: $!"; my $s=<$f>; my($g,$b); if($p=~/glb$/){ my $l=unpack 'V',substr $s,12,4; $g=decode_json(substr $s,20,$l); $b=substr $s,28+$l }else{ $g=decode_json($s); (my $q=$p)=~s/gltf$/bin/; open my $h,'<:raw',$q; $b=<$h> }
 my $m={g=>$g,b=>$b}; my $n=$g->{nodes}; $m->{par}=[(undef)x@$n]; for my $i(0..$#$n){ $m->{par}[$_]=$i for @{$n->[$i]{children}||[]}; $m->{id}{$n->[$i]{name}}=$i } 
 my @o; my @st=grep{!defined $m->{par}[$_]}0..$#$n; while(@st){my $i=shift @st;push @o,$i;push @st,@{$n->[$i]{children}||[]}} $m->{order}=\@o; $m }
sub acc{ my($m,$x,$n)=@_; my $a=$m->{g}{accessors}[$x]; my $v=$m->{g}{bufferViews}[$a->{bufferView}]; [unpack 'f<*',substr $m->{b},($v->{byteOffset}||0)+($a->{byteOffset}||0),$a->{count}*$n*4] }
sub clip{ my($m,$name)=@_; return $m->{clips}{$name} if $m->{clips}{$name}; my($a)=grep{$_->{name} eq $name}@{$m->{g}{animations}} or die "no clip $name"; my %t; my $len=0; for my $c(@{$a->{channels}}){ my $p=$c->{target}{path}; next if $p eq 'scale'; my $n=$p eq 'rotation'?4:3; my $s=$a->{samplers}[$c->{sampler}]; my $T=acc($m,$s->{input},1); $t{$c->{target}{node}}{$p}=[$T,acc($m,$s->{output},$n),$n]; $len=$T->[-1] if $T->[-1]>$len } $m->{clips}{$name}={t=>\%t,len=>$len} }
sub qn{ my $q=shift; my $l=sqrt($q->[0]**2+$q->[1]**2+$q->[2]**2+$q->[3]**2); [map{$_/$l}@$q] }
sub qm{ my($a,$b)=@_; my($x,$y,$z,$w)=@$a; my($X,$Y,$Z,$W)=@$b; [$w*$X+$x*$W+$y*$Z-$z*$Y,$w*$Y-$x*$Z+$y*$W+$z*$X,$w*$Z+$x*$Y-$y*$X+$z*$W,$w*$W-$x*$X-$y*$Y-$z*$Z] }
sub qi{ my $q=shift; [-$q->[0],-$q->[1],-$q->[2],$q->[3]] }
sub qv{ my($q,$v)=@_; my $r=qm(qm($q,[@$v,0]),qi($q)); [@$r[0..2]] }
sub qa{ my($ax,$deg)=@_; my $h=$deg*3.14159265358979/360; [(map{$_*sin $h}@$ax),cos $h] }
sub add{ [map{$_[0][$_]+$_[1][$_]}0..2] }
sub samp{ my($q,$t)=@_; my($T,$V,$n)=@$q; my $k=0; $k++ while $k<$#$T && $T->[$k+1]<=$t; my $k2=$k<$#$T?$k+1:$k; my $f=$k2>$k?($t-$T->[$k])/($T->[$k2]-$T->[$k]):0; $f=0 if $f<0; my @a=@$V[$n*$k..$n*$k+$n-1]; my @c=@$V[$n*$k2..$n*$k2+$n-1]; if($n==4){ my $d=0;$d+=$a[$_]*$c[$_] for 0..3; if($d<0){@c=map{-$_}@c;$d=-$d} if($d<0.9995){ my $h=atan2(sqrt(1-$d*$d),$d); my($u,$v)=(sin((1-$f)*$h)/sin $h,sin($f*$h)/sin $h); return [map{$u*$a[$_]+$v*$c[$_]}0..3]} } my $r=[map{$a[$_]*(1-$f)+$c[$_]*$f}0..$n-1]; $n==4?qn($r):$r }
sub locals{ my($m,$c,$t)=@_; my(@r,@p); my $n=$m->{g}{nodes}; for my $i(0..$#$n){ my $k=$c->{t}{$i}; $r[$i]=$k->{rotation}?samp($k->{rotation},$t):$n->[$i]{rotation}||[0,0,0,1]; $p[$i]=$k->{translation}?samp($k->{translation},$t):$n->[$i]{translation}||[0,0,0] } (\@r,\@p) }
sub globals{ my($m,$r,$p)=@_; my(@R,@P); for my $i(@{$m->{order}}){ my $q=$m->{par}[$i]; if(defined $q){ $R[$i]=qm($R[$q],$r->[$i]); $P[$i]=add($P[$q],qv($R[$q],$p->[$i])) }else{ $R[$i]=$r->[$i];$P[$i]=$p->[$i] } } (\@R,\@P) }
sub between{ my($a,$b,$t)=@_; my $d=0; $d+=$a->[$_]*$b->[$_] for 0..3; my $s=$d<0?-1:1; $d*=$s; my($x,$y)=(1-$t,$t); if($d<0.9995){ my $w=atan2(sqrt(1-$d*$d),$d); ($x,$y)=(sin($x*$w)/sin($w),sin($y*$w)/sin($w)) } my @q=map{$x*$a->[$_]+$y*$s*$b->[$_]}0..3; my $l=0; $l+=$_*$_ for @q; $l=sqrt $l; [map{$_/$l}@q] }
sub mix{ my($a,$b,$t)=@_; [map{$a->[$_]*(1-$t)+$b->[$_]*$t}0..$#$a] }
# Turns bone $i, in place, by a part $w of what it takes to bring direction $from onto $to.
sub aim{ my($m,$r,$p,$i,$from,$to,$w)=@_; my($f,$t)=map{ my $v=$_; my $l=sqrt($v->[0]**2+$v->[1]**2+$v->[2]**2); [map{$_/$l}@$v] }$from,$to; my $d=$f->[0]*$t->[0]+$f->[1]*$t->[1]+$f->[2]*$t->[2]; return if $w<=0 || $d<-0.999;
 my $q=between([0,0,0,1],qn([$f->[1]*$t->[2]-$f->[2]*$t->[1],$f->[2]*$t->[0]-$f->[0]*$t->[2],$f->[0]*$t->[1]-$f->[1]*$t->[0],1+$d]),$w); turned($m,$r,$p,$i,$q) }
# Turns bone $i, in place, by $q as seen from outside.
sub turned{ my($m,$r,$p,$i,$q)=@_; my($R)=globals($m,$r,$p); my $up=$R->[$m->{par}[$i]]; $r->[$i]=qm(qm(qi($up),qm($q,$up)),$r->[$i]) }
# Metres covered by time $t: speeding up to $v from $a to $b, stopping from $c to $d.
sub covered{ my($v,$a,$b,$c,$d,$t)=@_; return 0 if $t<=$a; my $s=0; my $u=$t<$b?$t:$b; $s+=($u-$a)**2/(2*($b-$a)); return $v*$s if $t<=$b; $u=$t<$c?$t:$c; $s+=$u-$b; return $v*$s if $t<=$c; $u=$t<$d?$t:$d; my $x=($u-$c)/($d-$c); $v*($s+($d-$c)*($x-$x*$x/2)) }
sub smooth{ my($a,$b,$t)=@_; my $x=($t-$a)/($b-$a); $x=0 if $x<0; $x=1 if $x>1; $x*$x*(3-2*$x) }
1;
