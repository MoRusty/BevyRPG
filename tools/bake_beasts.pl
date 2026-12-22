#!/usr/bin/env perl
# Prepares the wolf and the bull. Run it again only when a clip changes:
#
#   perl tools/bake_beasts.pl <folder with Wolf.glb and Bull.glb>
#
# For each it writes, under assets/characters/<beast>:
#   <beast>.glb  the model at its size in the game, with only the clips we use
#   poses.txt    where its joints are throughout each clip, as for people
#
# Clips that people have too go by the same names. The lunge and the charge are
# put together from several clips, and their forward travel is made up here.
use strict; use warnings;
use FindBin; use lib $FindBin::Bin; use Rig;
use JSON::PP;
my $from=shift or die "usage: $0 <folder with Wolf.glb and Bull.glb>\n";
my $FPS=60; my $BETWEEN=4;

# A pose of one source clip, or of two of them mixed.
sub at{ my($m,$name,$t)=@_; my $c=clip($m,$name); $t=0 if $t<0; $t=$c->{len} if $t>$c->{len}; [locals($m,$c,$t)] }
sub looped{ my($m,$name,$t)=@_; my $len=clip($m,$name)->{len}; at($m,$name,$t-$len*int($t/$len)) }
sub blend{ my($a,$b,$t)=@_; return $a if $t<=0; return $b if $t>=1; [[map{between($a->[0][$_],$b->[0][$_],$t)}0..$#{$a->[0]}],[map{mix($a->[1][$_],$b->[1][$_],$t)}0..$#{$a->[1]}]] }
# Metres covered at full speed `v`, picking up from `a` to `b` and stopping from `c` to `d`.
sub covered{ my($v,$a,$b,$c,$d,$t)=@_; return 0 if $t<=$a; my $s=0; my $u=$t<$b?$t:$b; $s+=($u-$a)**2/(2*($b-$a)); return $v*$s if $t<=$b; $u=$t<$c?$t:$c; $s+=$u-$b; return $v*$s if $t<=$c; $u=$t<$d?$t:$d; my $x=($u-$c)/($d-$c); $v*($s+($d-$c)*($x-$x*$x/2)) }
# Lowers the head by degrees at the neck and again at the head.
sub bowed{ my($m,$p,$neck,$head)=@_; my @r=@{$p->[0]}; for(['Neck1',$neck],['Head',$head]){ my $i=$m->{id}{$_->[0]}; my($R)=globals($m,\@r,$p->[1]); my $q=$R->[$m->{par}[$i]]; $r[$i]=qm(qm(qi($q),qm(qa([1,0,0],$_->[1]),$q)),$r[$i]) } [\@r,$p->[1]] }
# Breathing over the low end of a clip in which the head goes down.
sub low{ my($m,$name,$from,$to,$t)=@_; at($m,$name,($from+$to)/2-($to-$from)/2*cos(2*3.14159265*$t/3)) }

# name => [seconds, pose at a time, whether it is a swing, forward travel]
sub shared{ my($m,$i,$walk)=@_; (
 [Idle_Loop=>clip($m,'Idle')->{len},sub{ at($m,'Idle',$_[0]) }],
 [Walk_Loop=>clip($m,'Walk')->{len},sub{ at($m,'Walk',$_[0]) }],
 [Jog_Fwd_Loop=>clip($m,'Gallop')->{len},sub{ at($m,'Gallop',$_[0]) }],
 [Hit_Chest=>clip($m,'Idle_HitReact_Left')->{len},sub{ at($m,'Idle_HitReact_Left',$_[0]) }],
 [Hit_Head=>clip($m,'Idle_HitReact_Right')->{len},sub{ at($m,'Idle_HitReact_Right',$_[0]) }],
 # Head flung aside, then slowly shaken clear.
 [Reel=>1.0,sub{ my $t=shift; at($m,'Idle_HitReact_Right',$t<0.18?$t:0.18+($t-0.18)*0.58) }],
 # Bowled over, then back onto its feet the way it fell.
 [Knockback=>2.35,sub{ my $t=shift; at($m,'Death',$t<0.85?$t:0.75*(1-smooth(0.85,2.3,$t))) }],
 [Death01=>clip($m,'Death')->{len},sub{ at($m,'Death',$_[0]) }],
) }
my %beasts=(
 wolf=>{file=>'Wolf.glb',size=>0.5,
  hilt=>['Head',[0,0.0015,0.0008]],tip=>['Head',[0,0.0064,0.0010]],nose=>['Head',[0,0.0060,0.0012]],
  clips=>sub{ my $m=shift; (shared($m),
   [Sword_Idle=>3.0,sub{ low($m,'Idle_2_HeadLow',1.3,1.9,$_[0]) }],
   [Jump_Start=>clip($m,'Gallop_Jump')->{len},sub{ at($m,'Gallop_Jump',$_[0]) }],
   [Jump_Land=>0.42,sub{ at($m,'Jump_ToIdle',0.91+$_[0]) }],
   [Bite=>clip($m,'Attack')->{len},sub{ at($m,'Attack',$_[0]) },1,sub{ covered(3.4,0.20,0.27,0.34,0.44,$_[0]) }],
   # Sinks back as before a bite, then springs.
   [Lunge=>1.45,sub{ my $t=shift; blend(at($m,'Attack',$t),at($m,'Jump_ToIdle',$t-0.04),smooth(0.20,0.34,$t)) },1,sub{ covered(5.4,0.32,0.42,0.90,1.12,$_[0]) }],
  ) }},
 bull=>{file=>'Bull.glb',size=>0.42,
  # From horn tip to horn tip.
  hilt=>['Head',[-0.0114,-0.0006,0.0080]],tip=>['Head',[0.0114,-0.0006,0.0080]],nose=>['Head',[0,0.0130,0]],
  clips=>sub{ my $m=shift; my $stride=clip($m,'Gallop')->{len}; my $stop=0.6+3*$stride; (shared($m),
   [Sword_Idle=>3.0,sub{ low($m,'Idle_Headlow',1.0,2.0,$_[0]) }],
   [Jump_Start=>clip($m,'Gallop_Jump')->{len},sub{ at($m,'Gallop_Jump',$_[0]+0.2) }],
   [Jump_Land=>0.42,sub{ at($m,'Jump_toIdle',1.18+$_[0]) }],
   [Gore=>clip($m,'Attack_Headbutt')->{len},sub{ at($m,'Attack_Headbutt',$_[0]) },1,sub{ covered(3.0,0.42,0.47,0.55,0.70,$_[0]) }],
   # Gathers its hind legs with its head down, runs three strides, and skids.
   [Charge=>$stop+0.75,sub{ my $t=shift;
     my $gather=blend(at($m,'Attack_Kick',0.29*smooth(0,0.4,$t)),at($m,'Idle_Headlow',1.5),0.6*smooth(0,0.3,$t));
     my $run=looped($m,'Gallop',$t<0.6?0:$t-0.6);
     my $halt=at($m,'Jump_toIdle',1.25+($t-$stop)*0.75);
     # Horns forward, not up.
     my $bow=smooth(0.1,0.5,$t)*(1-smooth($stop,$stop+0.35,$t));
     bowed($m,blend(blend($gather,$run,smooth(0.58,0.74,$t)),$halt,smooth($stop-0.03,$stop+0.12,$t)),14*$bow,34*$bow) },1,
    sub{ covered(4.1,0.6,0.85,$stop,$stop+0.45,$_[0]) }],
  ) }},
);
my @joints=([hips=>'Back'],[chest=>'Torso3'],[neck=>'Neck1'],[head=>'Head'],
 (map{ my $s=$_; map{["$_->[0]_$s","$_->[1].$s$_->[2]"]}([shoulder=>'FrontUpperLeg',''],[elbow=>'FrontLowerLeg',''],[hand=>'FF','_end'],[thigh=>'BackUpperLeg',''],[knee=>'BackLowerLeg',''],[foot=>'FFB',''],[toe=>'FFB','_end']) }qw(L R)));

for my $beast(sort keys %beasts){ my $b=$beasts{$beast}; my $m=load("$from/$b->{file}"); my $g=$m->{g};
 my $dir="assets/characters/$beast"; mkdir $dir unless -d $dir;
 # The armature is a hundred times life size, and carries the beast's size too.
 my $k=100*$b->{size}; my $bin=''; my(@acc,@views);
 my $put=sub{ my($a,$bytes)=@_; $bin.="\0" while length($bin)%4; push @views,{buffer=>0,byteOffset=>length $bin,byteLength=>length $bytes}; $bin.=$bytes; push @acc,{%$a,bufferView=>$#views}; delete $acc[-1]{byteOffset}; $#acc };
 my %kept; my $keep=sub{ my $i=shift; $kept{$i}//=do{ my $a=$g->{accessors}[$i]; my $v=$g->{bufferViews}[$a->{bufferView}]; die "interleaved" if $v->{byteStride}; my $size={5121=>1,5123=>2,5125=>4,5126=>4}->{$a->{componentType}}*{SCALAR=>1,VEC2=>2,VEC3=>3,VEC4=>4,MAT4=>16}->{$a->{type}}; $put->($a,substr $m->{b},($v->{byteOffset}||0)+($a->{byteOffset}||0),$a->{count}*$size) } };
 for my $mesh(@{$g->{meshes}}){ for my $p(@{$mesh->{primitives}}){ $p->{attributes}{$_}=$keep->($p->{attributes}{$_}) for sort keys %{$p->{attributes}}; $p->{indices}=$keep->($p->{indices}) if defined $p->{indices} } }
 $_->{inverseBindMatrices}=$keep->($_->{inverseBindMatrices}) for @{$g->{skins}};
 $g->{nodes}[$m->{id}{AnimalArmature}]{scale}=[($k)x3];
 my @bones=grep{ my $n=$g->{nodes}[$_]; $m->{par}[$_] && !defined $n->{mesh} && $n->{name}!~/_end$|^Pole|^AnimalArmature$/ }0..$#{$g->{nodes}};
 my @all=(@joints,(map{[$_,@{$b->{$_}}]}qw(nose hilt tip)));
 my(@anims,@text,%moves);
 my @clips=map{ my($name,$len,$pose,$swing,$far)=@$_; my $count=int($len*$FPS+0.5)+1; [$name,$count,[map{ my $t=$_/$FPS; $pose->($t>$len?$len:$t) }0..$count-1],$swing,$far] }$b->{clips}->($m);
 # A bone that shifts in one clip is written in all of them: when clips are
 # mixed, Bevy leaves out the ones that say nothing about a bone.
 for my $c(@clips){ for my $f(@{$c->[2]}){ for my $i(@bones){ $moves{$i}||=grep{ abs($f->[1][$i][$_]-$g->{nodes}[$i]{translation}[$_])>1e-6 }0..2 } } }
 for(@clips){ my($name,$count,$f,$swing,$far)=@$_; my @f=@$f;
  my $floats=sub{ my($n,$minmax,@v)=@_; my %a=(componentType=>5126,count=>@v/$n,type=>{1=>'SCALAR',3=>'VEC3',4=>'VEC4'}->{$n}); if($minmax){ $a{min}=[$v[0]+0]; $a{max}=[$v[-1]+0] } $put->(\%a,pack 'f<*',@v) };
  my $in=$floats->(1,1,map{$_/$FPS}0..$count-1); my(@ch,@sa);
  for my $i(@bones){ my(@v,$last); for(@f){ my @q=@{$_->[0][$i]}; if($last){ my $d=0; $d+=$q[$_]*$last->[$_] for 0..3; @q=map{-$_}@q if $d<0 } $last=[@q]; push @v,@q }
   push @sa,{input=>$in,output=>$floats->(4,0,@v),interpolation=>'LINEAR'}; push @ch,{sampler=>$#sa,target=>{node=>$i,path=>'rotation'}};
   next unless $moves{$i}; my @p=map{@{$_->[1][$i]}}@f;
   push @sa,{input=>$in,output=>$floats->(3,0,@p),interpolation=>'LINEAR'}; push @ch,{sampler=>$#sa,target=>{node=>$i,path=>'translation'}} }
  push @anims,{name=>$name,channels=>\@ch,samplers=>\@sa};
  my $more=$swing?$BETWEEN:1; my $n=($count-1)*$more; push @text,sprintf "clip %s %d %d\n",$name,$n+1,$FPS*$more;
  for my $s(0..$n){ my $i=int($s/$more); my $p=$i<$count-1?blend($f[$i],$f[$i+1],$s/$more-$i):$f[$i]; my($R,$P)=globals($m,@$p);
   push @text,join(' ',map{sprintf '%.0f',$_*1000}($far?$far->($s/$more/$FPS):0),map{ my $i=$m->{id}{$_->[1]}; my $x=$P->[$i]; $x=add($x,qv($R->[$i],$_->[2])) if $_->[2]; map{$_*$k}@$x }@all)."\n" } }
 $g->{animations}=\@anims; $g->{accessors}=\@acc; $g->{bufferViews}=\@views; $bin.="\0" while length($bin)%4; $g->{buffers}=[{byteLength=>length $bin}]; $g->{asset}{generator}='tools/bake_beasts.pl';
 my $json=JSON::PP->new->canonical->encode($g); $json.=' ' while length($json)%4;
 open my $o,'>:raw',"$dir/$beast.glb" or die; print $o pack('a4VV','glTF',2,28+length($json)+length $bin),pack('Va4',length $json,'JSON'),$json,pack('Va4',length $bin,"BIN\0"),$bin; close $o;
 open $o,'>:raw',"$dir/poses.txt" or die; print $o "# Made by tools/bake_beasts.pl. Millimetres, facing +Z. After each clip's name,\n# frames and frames per second: forward travel, then x y z of each joint.\njoints ",join(' ',map{$_->[0]}@all),"\n",@text; close $o }
