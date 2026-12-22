# Prepares the village and the pines: one file for each thing that can be put
# down, life size, standing on its own middle.
#
#   perl tools/bake_village.pl <folder with Gate, Wall, House, Hut, OpenHut and Pines.glb>
use strict; use warnings; use lib 'tools'; use Rig; use JSON::PP;
my $from=shift or die "usage: $0 <folder with the downloaded models>\n";
my $dir='assets/village'; mkdir $dir unless -d $dir;

# Everything of a file as loose pieces: material, corners as [position, normal].
sub pieces{ my($file,$size)=@_; my $m=load("$from/$file"); my $g=$m->{g}; my($n)=grep{defined $_->{mesh}}@{$g->{nodes}}; my $q=$n->{rotation}||[0,0,0,1]; my @out;
 for my $p(@{$g->{meshes}[$n->{mesh}]{primitives}}){ my($v,$w)=map{acc($m,$p->{attributes}{$_},3)}qw(POSITION NORMAL); my $ix=$g->{accessors}[$p->{indices}]; my $bv=$g->{bufferViews}[$ix->{bufferView}]; my @i=unpack 'v*',substr $m->{b},($bv->{byteOffset}||0)+($ix->{byteOffset}||0),2*$ix->{count};
  my @x=map{ my $k=$_; [qv($q,[map{$_*$n->{scale}[0]*$size}@$v[3*$k..3*$k+2]]),qv($q,[@$w[3*$k..3*$k+2]])] }0..@$v/3-1;
  # Corners in the same place belong to the same piece.
  my %at; my @r=map{ my $k=join ',',map{sprintf '%.3f',$_}@{$x[$_][0]}; $at{$k}//=$_ }0..$#x; my $root=sub{ my $z=shift; $z=$r[$z] while $r[$z]!=$z; $z };
  for(my $t=0;$t<@i;$t+=3){ my $e=$root->($i[$t]); $r[$root->($i[$t+$_])]=$e for 1,2 }
  my %tri; for(my $t=0;$t<@i;$t+=3){ push @{$tri{$root->($i[$t])}},map{$x[$i[$t+$_]]}0..2 }
  push @out,{material=>$g->{materials}[$p->{material}],corners=>$tri{$_}} for sort{$a<=>$b}keys %tri }
 @out }
sub bounds{ my @l; for my $k(0..2){ my @s=sort{$a<=>$b}map{$_->[0][$k]}@{$_[0]{corners}}; push @l,$s[0],$s[-1] } @l }

sub put{ my($name,$x,$z,@pieces)=@_; my(%by,@order); for(@pieces){ my $n=$_->{material}{name}; push @order,$_->{material} unless $by{$n}; push @{$by{$n}},@{$_->{corners}} }
 my $bin=''; my(@acc,@views,@prims); my $add=sub{ my($a,$bytes)=@_; push @views,{buffer=>0,byteOffset=>length $bin,byteLength=>length $bytes}; $bin.=$bytes; $bin.="\0" while length($bin)%4; push @acc,{%$a,bufferView=>$#views}; $#acc };
 for my $mat(@order){ my(%seen,@v,@n,@i); for(@{$by{$mat->{name}}}){ my @p=($_->[0][0]-$x,$_->[0][1],$_->[0][2]-$z); my $k=join ',',map{sprintf '%.4f',$_}@p,@{$_->[1]}; push @i,$seen{$k}//=do{ push @v,@p; push @n,@{$_->[1]}; @v/3-1 } }
  my(@lo,@hi); for my $k(0..2){ my @s=sort{$a<=>$b}map{$v[3*$_+$k]}0..@v/3-1; push @lo,$s[0]; push @hi,$s[-1] }
  push @prims,{material=>$#prims+1,attributes=>{POSITION=>$add->({componentType=>5126,count=>@v/3,type=>'VEC3',min=>\@lo,max=>\@hi},pack 'f<*',@v),NORMAL=>$add->({componentType=>5126,count=>@n/3,type=>'VEC3'},pack 'f<*',@n)},indices=>$add->({componentType=>5123,count=>scalar@i,type=>'SCALAR'},pack 'v*',@i)} }
 my @m=map{ my $x=$_; +{name=>$x->{name},pbrMetallicRoughness=>{baseColorFactor=>$x->{pbrMetallicRoughness}{baseColorFactor}||[1,1,1,1],metallicFactor=>0,roughnessFactor=>0.9}} }@order;
 my $json=JSON::PP->new->canonical->encode({asset=>{version=>'2.0',generator=>'tools/bake_village.pl'},scene=>0,scenes=>[{nodes=>[0]}],nodes=>[{name=>$name,mesh=>0}],meshes=>[{name=>$name,primitives=>\@prims}],materials=>\@m,accessors=>\@acc,bufferViews=>\@views,buffers=>[{byteLength=>length $bin}]}); $json.=' ' while length($json)%4;
 open my $o,'>:raw',"$dir/$name.glb" or die; print $o pack('a4VV','glTF',2,28+length($json)+length $bin),pack('Va4',length $json,'JSON'),$json,pack('Va4',length $bin,"BIN\0"),$bin; close $o;
 my(@lo,@hi); for my $k(0..2){ my @s=sort{$a<=>$b}map{$acc[$_->{attributes}{POSITION}]{min}[$k]}@prims; my @t=sort{$a<=>$b}map{$acc[$_->{attributes}{POSITION}]{max}[$k]}@prims; push @lo,$s[0]; push @hi,$t[-1] } printf "%-9s x %.2f..%.2f y %.2f..%.2f z %.2f..%.2f\n",$name,map{($lo[$_],$hi[$_])}0..2 }

# The gate stands open: its doors, handles and planks, are left out.
put('gate',0,0,grep{ my @b=bounds($_); !($b[0]>-0.19*9 && $b[1]<0.19*9 && $b[3]<0.31*9) }pieces('Gate.glb',9));
put('wall',0,0,pieces('Wall.glb',9));
put('house',-0.095*8,-0.13*8,pieces('House.glb',8));
put('hut',0.325*7,0,pieces('Hut.glb',7));
put('shelter',0,0,pieces('OpenHut.glb',7));

# The pines come as a group. Each branch belongs to the nearest trunk.
my @pines=pieces('Pines.glb',9); my @trunks=map{ my @b=bounds($_); {x=>($b[0]+$b[1])/2,z=>($b[4]+$b[5])/2,parts=>[$_],b=>\@b} }grep{$_->{material}{name} eq 'Wood'}@pines;
for my $p(grep{$_->{material}{name} ne 'Wood'}@pines){ my @b=bounds($p); my($x,$z)=(($b[0]+$b[1])/2,($b[4]+$b[5])/2); my($t)=sort{ ($a->{x}-$x)**2+($a->{z}-$z)**2 <=> ($b->{x}-$x)**2+($b->{z}-$z)**2 }@trunks; push @{$t->{parts}},$p }
my $n=0; put('pine_'.$n++,$_->{x},$_->{z},@{$_->{parts}}) for @trunks[0,3,5,7];
