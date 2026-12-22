#!/usr/bin/env perl
# Prepares the sword animations. Run it again only when a clip changes:
#
#   perl tools/bake_animations.pl <path to UAL2_Standard.glb>
#
# It writes, next to the character model:
#   sword.gltf, sword.bin  clips from Universal Animation Library 2, renamed to
#                          our skeleton's bones, which are otherwise the same
#   poses.txt              where the joints and blade are throughout each clip,
#                          so that the simulation can tell what a blade touches
#
# Forward travel is taken out of the sword clips and written to poses.txt, for
# the simulation to move the character by.
use strict; use warnings;
use JSON::PP;
use FindBin; use lib $FindBin::Bin; use Rig;
my $dir='assets/characters/mannequin'; my $src=shift or die "usage: $0 UAL2_Standard.glb\n";
my $A=load("$dir/AnimationLibrary_Godot_Standard.gltf"); my $B=load($src);
my %side=(l=>'L',r=>'R');
my %limb=(clavicle=>'shoulder',upperarm=>'upper_arm',lowerarm=>'forearm',hand=>'hand',thigh=>'thigh',calf=>'shin',foot=>'foot',ball=>'toe');
sub ours{ my $n=shift; return 'DEF-hips' if $n eq 'pelvis'; return 'DEF-neck' if $n eq 'neck_01'; return 'DEF-head' if $n eq 'Head'; return 'root' if $n eq 'root';
 return "DEF-spine.00$1" if $n=~/^spine_0(\d)$/; return "DEF-$limb{$1}.$side{$2}" if $n=~/^([a-z]+)_([lr])$/ && $limb{$1};
 return "DEF-thumb.$1.$side{$2}" if $n=~/^thumb_(0[123])_([lr])$/; return "DEF-f_$1.$2.$side{$3}" if $n=~/^([a-z]+)_(0[123])_([lr])$/; return }
my $SPINE=$A->{id}{'DEF-spine.001'}; my $NECK=$A->{id}{'DEF-neck'}; my $HIPS=$A->{id}{'DEF-hips'};
my $GUARD_Z=-0.08; my $FPS=60;
# A blade moves up to a metre in a sixtieth of a second, along a curve. So swings
# get this many poses for each frame, in between as the game shows them.
my $BETWEEN=4;

# Straightens the sword arm and points the blade ahead, by a part $w.
sub thrust{ my($r,$p,$w)=@_; return if $w<=0; my @arm=map{$A->{id}{"DEF-$_.R"}}qw(upper_arm forearm hand);
 for my $k(0..2){ my($R,$P)=globals($A,$r,$p); my $from=$k<2?[map{$P->[$arm[$k+1]][$_]-$P->[$arm[$k]][$_]}0..2]:qv($R->[$arm[2]],[0,0,1]); aim($A,$r,$p,$arm[$k],$from,$k<2?[0.18,0.10,1]:[0.03,-0.06,1],$w) } }
# Off the ground by $up metres, with legs drawn up as in a jump by a part $w.
my $JUMP=clip($A,'Jump_Start');
sub airborne{ my($r,$p,$up,$w)=@_; my($R)=globals($A,$r,$p); $p->[$HIPS]=add($p->[$HIPS],qv(qi($R->[$A->{par}[$HIPS]]),[0,$up,0])); my($legs)=locals($A,$JUMP,0.45);
 for my $b(qw(thigh shin foot toe)){ for my $s(qw(L R)){ my $i=$A->{id}{"DEF-$b.$s"}; $r->[$i]=between($r->[$i],$legs->[$i],$w) } } }
# Straight lines through pairs of numbers.
sub through{ my($x,@at)=@_; for(my $i=2;$i<@at;$i+=2){ return $at[$i-1]+($at[$i+1]-$at[$i-1])*($x-$at[$i-2])/($at[$i]-$at[$i-2]) if $x<=$at[$i] } $at[-1] }

# name => [clips to join end to end, whether they travel, adjustment, and for
# some: seconds, when in the clips to be, how far to have gone, a last change]
my @new=(
 [Slash_Rising=>['Sword_Regular_A','Sword_Regular_A_Rec'],1],
 # Leans far forward, so its cut is at waist height. Straightening the back
 # lifts it to the neck, where it can be ducked.
 [Slash_Level=>['Sword_Regular_B','Sword_Regular_B_Rec'],1,sub{ my $t=shift; 38*smooth(0,0.17,$t)*(1-smooth(0.45,1.1,$t)) }],
 # The same cut leaning further in, at knee height, to be jumped.
 [Slash_Low=>["Sword_Regular_B","Sword_Regular_B_Rec"],1,sub{ my $t=shift; -16*smooth(0,0.17,$t)*(1-smooth(0.45,1.1,$t)) }],
 [Slash_Finish=>['Sword_Regular_C'],1],
 # A dash whose sideways cut is made into a thrust.
 [Stab_Dash=>['Sword_Dash_RM'],1,undef,{far=>sub{ covered(12.5,0.17,0.24,0.42,0.52,$_[0]) },fix=>sub{ my($r,$p,$t)=@_; thrust($r,$p,smooth(0.18,0.27,$t)*(1-smooth(0.60,0.95,$t))) }}],
 # The overhead end of the combo, done while leaping.
 [Slash_Leap=>['Sword_Regular_C'],1,undef,{len=>1.75,
  at=>sub{ through($_[0],0,0.40,0.40,0.56,0.44,0.60,0.58,0.73,1.75,1.93) },
  far=>sub{ my $x=($_[0]-0.10)/0.46; $x=0 if $x<0; $x=1 if $x>1; 3.0*$x },
  fix=>sub{ my($r,$p,$t)=@_; my $x=($t-0.12)/0.42; my $h=$x>0&&$x<1?4*$x*(1-$x):0; airborne($r,$p,0.95*$h,smooth(0.10,0.24,$t)*(1-smooth(0.42,0.54,$t))) }}],
 [Parry=>['Sword_Block'],0],
 [Reel=>['Idle_Shield_Break'],0],
 # Thrown flat, then back up.
 [Knockback=>['Hit_Knockback','LayToIdle'],0],
);
my(@baked,$bin); $bin=''; my(@acc,@views,@anims);
sub put{ my($data,$n,$minmax)=@_; push @views,{buffer=>0,byteOffset=>length $bin,byteLength=>4*@$data}; my %a=(bufferView=>$#views,componentType=>5126,count=>@$data/$n,type=>{1=>'SCALAR',3=>'VEC3',4=>'VEC4'}->{$n}); if($minmax){ $a{min}=[$data->[0]+0]; $a{max}=[$data->[-1]+0] } $bin.=pack 'f<*',@$data; push @acc,\%a; $#acc }
for my $new(@new){ my($name,$parts,$travels,$raise,$own)=@$new; my @c=map{clip($B,$_)}@$parts; my $len=0; $len+=$_->{len} for @c; $len=$own->{len} if $own->{len}; my $count=int($len*$FPS+0.5)+1; my(@T,@frames,@root);
 for my $k(0..$count-1){ my $t=$k/$FPS; $t=$len if $t>$len; push @T,$t; my $u=$own->{at}?$own->{at}->($t):$t; my $c=$c[0]; if(@c>1&&$u>$c->{len}){ $u-=$c->{len}; $c=$c[1] }
  my($r,$p)=locals($B,$c,$u); my @r=map{$_->{rotation}||[0,0,0,1]}@{$A->{g}{nodes}}; my @p=map{$_->{translation}||[0,0,0]}@{$A->{g}{nodes}};
  for my $i(0..$#{$B->{g}{nodes}}){ my $o=ours($B->{g}{nodes}[$i]{name}); next unless defined $o && defined $A->{id}{$o}; $r[$A->{id}{$o}]=$r->[$i]; $p[$A->{id}{$o}]=$p->[$i] }
  # Only the bones are written, so whatever moves above the hips goes into them.
  { my($R,$P)=globals($A,\@r,\@p); my($hr,$hp)=($R->[$HIPS],$P->[$HIPS]);
    for my $i(0..$#r){ my $n=$A->{g}{nodes}[$i]; next if $n->{name}=~/^DEF/; $r[$i]=$n->{rotation}||[0,0,0,1]; $p[$i]=$n->{translation}||[0,0,0] }
    ($R,$P)=globals($A,\@r,\@p); my $q=$A->{par}[$HIPS]; my $o=$P->[$q];
    $r[$HIPS]=qm(qi($R->[$q]),$hr); $p[$HIPS]=qv(qi($R->[$q]),[map{$hp->[$_]-$o->[$_]}0..2]) }
  my $z=0; if($travels){ my($R,$P)=globals($A,\@r,\@p); $z=$P->[$HIPS][2]-$GUARD_Z; my $q=$A->{par}[$HIPS]; $p[$HIPS]=add($p[$HIPS],qv(qi($R->[$q]),[0,0,-$z])) } $z=$own->{far}->($t) if $own->{far}; push @root,$z;
  $own->{fix}->(\@r,\@p,$t) if $own->{fix};
  if($raise){ for my $j([$SPINE,-$raise->($t)],[$NECK,0.6*$raise->($t)]){ my($R)=globals($A,\@r,\@p); my $q=$R->[$A->{par}[$j->[0]]]; $r[$j->[0]]=qm(qm(qi($q),qm(qa([1,0,0],$j->[1]),$q)),$r[$j->[0]]) } }
  push @frames,[\@r,\@p] }
 my $in=put(\@T,1,1); my(@ch,@sa);
 for my $i(0..$#{$A->{g}{nodes}}){ next unless $A->{g}{nodes}[$i]{name}=~/^DEF/; my @v; my $last; for(@frames){ my @q=@{$_->[0][$i]}; if($last){ my $d=0;$d+=$q[$_]*$last->[$_] for 0..3; @q=map{-$_}@q if $d<0 } $last=[@q]; push @v,@q } push @sa,{input=>$in,output=>put(\@v,4),interpolation=>'LINEAR'}; push @ch,{sampler=>$#sa,target=>{node=>$i,path=>'rotation'}} }
 push @sa,{input=>$in,output=>put([map{@{$_->[1][$HIPS]}}@frames],3),interpolation=>'LINEAR'}; push @ch,{sampler=>$#sa,target=>{node=>$HIPS,path=>'translation'}};
 push @anims,{name=>$name,channels=>\@ch,samplers=>\@sa}; 
 if($travels){ my(@fine,@far);
  for my $k(0..($#frames)*$BETWEEN){ my $i=int($k/$BETWEEN); my $t=$k/$BETWEEN-$i; my $j=$i<$#frames?$i+1:$i; my($a,$b)=@frames[$i,$j];
   push @fine,[[map{between($a->[0][$_],$b->[0][$_],$t)}0..$#{$a->[0]}],[map{mix($a->[1][$_],$b->[1][$_],$t)}0..$#{$a->[1]}]]; push @far,$root[$i]*(1-$t)+$root[$j]*$t }
  push @baked,[$name,\@fine,\@far,$FPS*$BETWEEN] }
 else{ push @baked,[$name,\@frames,\@root,$FPS] } }

my @nodes=map{ my %n=%$_; delete @n{qw(mesh skin)}; \%n }@{$A->{g}{nodes}};
my $gltf={asset=>{version=>'2.0',generator=>'tools/bake_animations.pl'},scene=>0,scenes=>$A->{g}{scenes},nodes=>\@nodes,animations=>\@anims,accessors=>\@acc,bufferViews=>\@views,buffers=>[{uri=>'sword.bin',byteLength=>length $bin}]};
open my $o,'>:raw',"$dir/sword.gltf" or die; print $o JSON::PP->new->canonical->encode($gltf); close $o; open $o,'>:raw',"$dir/sword.bin" or die; print $o $bin; close $o;

for my $name(qw(Idle_Loop Sword_Idle Walk_Loop Jog_Fwd_Loop Crouch_Idle_Loop Crouch_Fwd_Loop Jump_Start Jump_Loop Jump_Land Roll Hit_Chest Hit_Head Death01)){ my $c=clip($A,$name); my $count=int($c->{len}*$FPS+0.5)+1; my @f=map{ my $t=$_/$FPS; $t=$c->{len} if $t>$c->{len}; [locals($A,$c,$t)] }0..$count-1; push @baked,[$name,\@f,[(0)x$count],$FPS] }
my @joints=((map{[$_->[0],"DEF-$_->[1]",[0,$_->[2],0]]}([hips=>'hips',0],[chest=>'spine.003',0],[neck=>'neck',0],[head=>'head',0.1])),
 (map{ my $s=$_; map{["$_->[0]_$s","DEF-$_->[1].$s",[0,$_->[2],0]]}([shoulder=>'upper_arm',0],[elbow=>'forearm',0],[hand=>'hand',0.06],[thigh=>'thigh',0],[knee=>'shin',0],[foot=>'foot',0],[toe=>'toe',0]) }qw(L R)),
 [nose=>'DEF-head',[0,0.08,0.12]],
 [hilt=>'DEF-hand.R',[0,0.09,0.12]],[tip=>'DEF-hand.R',[0,0.09,0.97]]);
open $o,'>:raw',"$dir/poses.txt" or die;
print $o "# Made by tools/bake_animations.pl. Millimetres, facing +Z. After each clip's\n# name, frames and frames per second: forward travel, then x y z of each joint.\njoints ",join(' ',map{$_->[0]}@joints),"\n";
for(@baked){ my($name,$f,$root,$rate)=@$_; print $o "clip $name ",scalar@$f," $rate\n"; for my $k(0..$#$f){ my($R,$P)=globals($A,@{$f->[$k]}); my @v=$root->[$k]; for my $j(@joints){ my $i=$A->{id}{$j->[1]}; push @v,@{add($P->[$i],qv($R->[$i],$j->[2]))} } print $o join(' ',map{sprintf '%.0f',$_*1000}@v),"\n" } }
