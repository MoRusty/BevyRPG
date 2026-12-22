#!/usr/bin/env perl
# Prepares every beast. Run it again only when a clip changes:
#
#   perl tools/bake_beasts.pl <folder with Wolf, Bull, Bat, Spider and Dragon.glb>
#
# For each it writes, under assets/characters/<beast>:
#   <beast>.glb  the model at its size in the game, with only the clips we use
#   poses.txt    where its joints are throughout each clip, as for people
#
# Clips that people have too go by the same names. Most attacks are put together
# or changed here, and their forward travel and height are made up.
use strict; use warnings;
use FindBin; use lib $FindBin::Bin; use Rig;
use JSON::PP;
my $from=shift or die "usage: $0 <folder with the downloaded models>\n";
my $FPS=60; my $BETWEEN=4;

# A pose of one source clip, or of two of them mixed.
sub at{ my($m,$name,$t)=@_; my $c=clip($m,$name); $t=0 if $t<0; $t=$c->{len} if $t>$c->{len}; [locals($m,$c,$t)] }
sub looped{ my($m,$name,$t)=@_; my $len=clip($m,$name)->{len}; at($m,$name,$t-$len*int($t/$len)) }
sub blend{ my($a,$b,$t)=@_; return $a if $t<=0; return $b if $t>=1; [[map{between($a->[0][$_],$b->[0][$_],$t)}0..$#{$a->[0]}],[map{mix($a->[1][$_],$b->[1][$_],$t)}0..$#{$a->[1]}]] }
# Lowers the head by degrees at the neck and again at the head.
sub bowed{ my($m,$p,$neck,$head)=@_; my @r=@{$p->[0]}; for(['Neck1',$neck],['Head',$head]){ my $i=$m->{id}{$_->[0]}; my($R)=globals($m,\@r,$p->[1]); my $q=$R->[$m->{par}[$i]]; $r[$i]=qm(qm(qi($q),qm(qa([1,0,0],$_->[1]),$q)),$r[$i]) } [\@r,$p->[1]] }
# Breathing over the low end of a clip in which the head goes down.
sub low{ my($m,$name,$from,$to,$t)=@_; at($m,$name,($from+$to)/2-($to-$from)/2*cos(2*3.14159265*$t/3)) }

sub copied{ my $p=shift; [[@{$p->[0]}],[@{$p->[1]}]] }
# Leans the whole body forward by degrees.
sub leaning{ my($m,$p,$bone,$deg)=@_; $p=copied($p); turned($m,@$p,$m->{id}{$bone},qa([1,0,0],$deg)); $p }
# Lifts it by so much of the model's own size.
sub lifted{ my($m,$p,$bone,$up)=@_; $p=copied($p); my $i=$m->{id}{$bone}; my($R)=globals($m,@$p); $p->[1][$i]=add($p->[1][$i],qv(qi($R->[$m->{par}[$i]]),[0,$up/100,0])); $p }
# Straight lines through pairs of numbers.
sub through{ my($x,@at)=@_; return $at[1] if $x<=$at[0]; for(my $i=2;$i<@at;$i+=2){ return $at[$i-1]+($at[$i+1]-$at[$i-1])*($x-$at[$i-2])/($at[$i]-$at[$i-2]) if $x<=$at[$i] } $at[-1] }
# The same, easing in and out of each.
sub eased{ my($x,@at)=@_; return $at[1] if $x<=$at[0]; for(my $i=2;$i<@at;$i+=2){ return $at[$i-1]+($at[$i+1]-$at[$i-1])*smooth($at[$i-2],$at[$i],$x) if $x<=$at[$i] } $at[-1] }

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
# What the bat and the dragon share: always on the wing, `$up` off the ground.
sub flier{ my($m,$name,$up)=@_; my $c=sub{ "${name}Armature|${name}_$_[0]" }; my $len=clip($m,$c->('Flying'))->{len};
 my $fly=sub{ my($t,$lean)=@_; lifted($m,leaning($m,looped($m,$c->('Flying'),$t),'BodyRoot',$lean),'BodyRoot',$up) };
 my $hurt=sub{ lifted($m,at($m,$c->('Hit'),$_[0]),'BodyRoot',$up) };
 my $drop=sub{ my $t=shift; lifted($m,at($m,$c->('Death'),$t),'BodyRoot',$up*(1-smooth(0.35,0.80,$t))) }; (
 [Idle_Loop=>$len,sub{ $fly->($_[0],0) }],
 [Walk_Loop=>$len,sub{ $fly->($_[0],8) }],
 [Jog_Fwd_Loop=>$len,sub{ $fly->($_[0],24) }],
 [Hit_Chest=>0.8,$hurt],[Hit_Head=>0.8,$hurt],
 [Reel=>1.0,sub{ my $t=shift; $hurt->($t<0.2?$t:0.2+($t-0.2)*0.75) }],
 [Knockback=>2.35,sub{ my $t=shift; $drop->($t<0.9?$t:0.9*(1-smooth(0.95,2.3,$t))) }],
 [Death01=>1.2,$drop],
 [Sword_Idle=>$len,sub{ $fly->($_[0],0) }],
 [Jump_Start=>$len,sub{ $fly->($_[0],0) }],
 [Jump_Land=>$len,sub{ $fly->($_[0],0) }],
) }
my $winged=[[hips=>'BodyRoot'],[chest=>'Body',[0,0.0025,0]],[neck=>'Neck'],[head=>'Head'],
 (map{ my $s=$_; map{["$_->[0]_$s","$_->[1].$s$_->[2]"]}([shoulder=>'Wing1',''],[elbow=>'Wing3',''],[hand=>'Wing4','_end'],[thigh=>'UpperLeg',''],[knee=>'LowerLeg',''],[foot=>'Feet',''],[toe=>'Feet','_end']) }qw(L R))];
my %beasts=(
 bat=>{file=>'Bat.glb',size=>0.5,joints=>$winged,
  hilt=>['Face'],tip=>['Nose_end'],nose=>['Nose_end'],
  clips=>sub{ my $m=shift; my $up=1.6; (flier($m,'Bat',$up),
   # Rears back, then drops on its prey with its teeth first.
   [Swoop=>1.25,sub{ my $t=shift; lifted($m,leaning($m,at($m,'BatArmature|Bat_Attack2',$t),'BodyRoot',eased($t,0.10,0,0.28,22,0.50,22,0.80,0)),'BodyRoot',eased($t,0,$up,0.12,$up+0.3,0.27,0.1,0.52,0.1,1.0,$up)) },1,sub{ covered(8.0,0.18,0.24,0.46,0.60,$_[0]) }],
    # Spins right round with its wings out, high enough to duck under.
   [Wing_Slash=>0.88,sub{ my $t=shift; lifted($m,at($m,'BatArmature|Bat_Attack',$t),'BodyRoot',eased($t,0,$up,0.22,2.1,0.60,2.1,0.88,$up)) },1,sub{ covered(5.5,0.18,0.25,0.48,0.62,$_[0]) }],
  ) }},
 dragon=>{file=>'Dragon.glb',size=>1.5,joints=>$winged,
  tail_mid=>['Tail3'],tail_tip=>['Tail4_end'],
  hilt=>['Face'],tip=>['Nose_end'],nose=>['Nose_end'],
  clips=>sub{ my $m=shift; my $fly=sub{ looped($m,'DragonArmature|Dragon_Flying',$_[0]) }; (flier($m,'Dragon',0),
   [Wing_Slash=>0.88,sub{ my $t=shift; lifted($m,at($m,'DragonArmature|Dragon_Attack',$t),'BodyRoot',eased($t,0,0,0.25,-0.12,0.60,-0.12,0.88,0)) },1,sub{ covered(7.0,0.20,0.27,0.44,0.60,$_[0]) }],
   # Beats its wings together, twice.
   [Wing_Gust=>2.1,sub{ my $t=shift; my $rear=eased($t,0,0,0.55,-20,0.80,12,1.12,-16,1.36,14,1.9,0);
     lifted($m,leaning($m,$fly->(through($t,0,0,0.60,0.02,0.80,0.30,1.14,0.86,1.34,1.14,2.1,1.667)),'BodyRoot',$rear),'BodyRoot',eased($t,0,0,0.55,0.35,0.80,0.05,1.12,0.30,1.36,0.05,2.1,0)) },1],
   # Rears up, then snaps down at whoever is in front of it.
   [Bite=>1.1,sub{ my $t=shift; lifted($m,leaning($m,at($m,'DragonArmature|Dragon_Attack2',$t*0.9),'BodyRoot',eased($t,0.20,0,0.42,28,0.56,28,0.95,0)),'BodyRoot',eased($t,0,0,0.25,0.15,0.42,-0.12,0.56,-0.12,1.0,0)) },1,sub{ covered(6.0,0.28,0.36,0.44,0.56,$_[0]) }],
   # Climbs out of reach, then falls on them.
   [Dive=>3.0,sub{ my $t=shift; lifted($m,leaning($m,$fly->(through($t,0,0,0.95,1.667,1.25,1.72,1.72,1.68,3.0,3.333)),'BodyRoot',eased($t,0,0,0.30,-14,0.95,-6,1.28,38,1.52,30,1.78,-12,2.5,0)),'BodyRoot',eased($t,0.10,0,0.90,2.6,1.18,2.7,1.60,0,3.0,0)) },1,sub{ covered(17.0,1.16,1.32,1.62,1.95,$_[0]) }],
  ) }},
 spider=>{file=>'Spider.glb',size=>0.6,eyes=>'Material.001',
  joints=>[[hips=>'Abdomen'],[chest=>'Thorax'],[neck=>'Head'],[head=>'Head',[0,0.009,0]],
   (map{ my $s=$_; map{["$_->[0]_$s","$_->[1].$s".($_->[2]||'')]}([shoulder=>'FrontLeg'],[elbow=>'FrontLeg2'],[hand=>'FrontLeg3','_end'],[thigh=>'BackLeg'],[knee=>'BackLeg2'],[foot=>'BackLeg3'],[toe=>'BackLeg3','_end'],
     [mid_elbow=>'MidFrontLeg2'],[mid_hand=>'MidFrontLeg3','_end'],[mid_knee=>'MidBackLeg2'],[mid_foot=>'MidBackLeg3','_end']) }qw(L R))],
  tail_tip=>['Abdomen_end'],
  hilt=>['Head',[0,0.006,0]],tip=>['Head',[0,0.0165,0]],nose=>['Head',[0,0.0135,0]],
  clips=>sub{ my $m=shift; my $c=sub{ "SpiderArmature|Spider_$_[0]" }; my $walk=clip($m,$c->('Walk'))->{len}; my $idle=clip($m,$c->('Idle'))->{len};
   # Front legs straight ahead instead of out to the sides, by a part.
   my $ahead=sub{ my($p,$w)=@_; $p=copied($p); turned($m,@$p,$m->{id}{"FrontLeg.$_"},qa([0,1,0],($_ eq 'L'?-1:1)*27*$w)) for qw(L R); $p };
   my $flinch=sub{ at($m,$c->('Attack'),through($_[0],0,0,0.10,0.18,0.45,0.02)) };
   my $down=sub{ at($m,$c->('Death'),$_[0]) };
   my $crouch=sub{ at($m,$c->('Jump'),0.17*$_[0]) }; (
   [Idle_Loop=>$idle,sub{ at($m,$c->('Idle'),$_[0]) }],
   [Walk_Loop=>$walk,sub{ at($m,$c->('Walk'),$_[0]) }],
   [Jog_Fwd_Loop=>$walk/2,sub{ at($m,$c->('Walk'),2*$_[0]) }],
   [Hit_Chest=>0.45,$flinch],[Hit_Head=>0.45,$flinch],
   [Reel=>1.0,sub{ at($m,$c->('Attack'),0.18*eased($_[0],0,0,0.12,1,0.6,0.8,1.0,0)) }],
   [Knockback=>2.35,sub{ my $t=shift; $down->($t<0.7?$t:0.7*(1-smooth(0.9,2.3,$t))) }],
   [Death01=>1.04,$down],
   [Sword_Idle=>2.0,sub{ $crouch->(0.45+0.2*sin(3.14159265*$_[0])) }],
   [Jump_Start=>0.7,sub{ at($m,$c->('Jump'),$_[0]) }],
   [Jump_Land=>0.42,sub{ at($m,$c->('Jump'),0.6+$_[0]) }],
   # Raises both front legs, then drives them in.
   [Leg_Stab=>0.75,sub{ my $t=shift; $ahead->(at($m,$c->('Attack'),$t),smooth(0.10,0.30,$t)*(1-smooth(0.52,0.72,$t))) },1,sub{ covered(4.0,0.28,0.33,0.40,0.52,$_[0]) }],
   # Sinks down, springs, and lands front legs first.
   [Pounce=>1.75,sub{ my $t=shift; my $jump=at($m,$c->('Jump'),through($t,0,0,0.45,0.20,0.60,0.33,0.80,0.42,1.05,0.58,1.20,0.62,1.60,0.71));
     my $claws=smooth(0.62,0.85,$t)*(1-smooth(1.08,1.35,$t)); my $p=blend($jump,at($m,$c->('Attack'),0.30),0.55*$claws);
     $p->[1][$m->{id}{Body}]=$jump->[1][$m->{id}{Body}]; $ahead->($p,$claws) },1,sub{ covered(8.0,0.50,0.60,0.98,1.12,$_[0]) }],
  ) }},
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

for my $beast(sort keys %beasts){ my $b=$beasts{$beast}; my $m=load("$from/$b->{file}"); my $g=$m->{g}; my($arm)=grep{/Armature$/}keys %{$m->{id}};
 my $dir="assets/characters/$beast"; mkdir $dir unless -d $dir;
 # The armature is a hundred times life size, and carries the beast's size too.
 my $k=100*$b->{size}; my $bin=''; my(@acc,@views);
 my $put=sub{ my($a,$bytes)=@_; $bin.="\0" while length($bin)%4; push @views,{buffer=>0,byteOffset=>length $bin,byteLength=>length $bytes}; $bin.=$bytes; push @acc,{%$a,bufferView=>$#views}; delete $acc[-1]{byteOffset}; $#acc };
 my %kept; my $keep=sub{ my $i=shift; $kept{$i}//=do{ my $a=$g->{accessors}[$i]; my $v=$g->{bufferViews}[$a->{bufferView}]; die "interleaved" if $v->{byteStride}; my $size={5121=>1,5123=>2,5125=>4,5126=>4}->{$a->{componentType}}*{SCALAR=>1,VEC2=>2,VEC3=>3,VEC4=>4,MAT4=>16}->{$a->{type}}; $put->($a,substr $m->{b},($v->{byteOffset}||0)+($a->{byteOffset}||0),$a->{count}*$size) } };
 for my $mesh(@{$g->{meshes}}){ for my $p(@{$mesh->{primitives}}){ $p->{attributes}{$_}=$keep->($p->{attributes}{$_}) for sort keys %{$p->{attributes}}; $p->{indices}=$keep->($p->{indices}) if defined $p->{indices} } }
 $_->{inverseBindMatrices}=$keep->($_->{inverseBindMatrices}) for @{$g->{skins}};
 $g->{nodes}[$m->{id}{$arm}]{scale}=[($k)x3];
 if($b->{eyes}){ $_->{name} eq $b->{eyes} and $_->{name}='Eyes' for @{$g->{materials}} }
 my @bones=grep{ my $n=$g->{nodes}[$_]; $m->{par}[$_] && !defined $n->{mesh} && $n->{name}!~/_end$|^Pole|Armature$/ }0..$#{$g->{nodes}};
 my @all=(@{$b->{joints}||\@joints},(map{[$_,@{$b->{$_}}]}grep{$b->{$_}}qw(nose hilt tip tail_mid tail_tip)));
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
