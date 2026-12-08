#!/usr/bin/env perl
# with-timeout.pl <seconds> <command> [args...]: runs the command in its own process group and kills the
# group when the time is up (macOS has no timeout(1)). Exit 124 on a timeout, else the command's own.
use strict;
use warnings;
my $secs = shift @ARGV;
die "usage: with-timeout.pl <seconds> <command> [args...]\n" unless defined $secs && @ARGV;
my $pid = fork();
die "fork: $!" unless defined $pid;
if ($pid == 0) {
    setpgrp(0, 0);
    exec @ARGV or die "exec $ARGV[0]: $!\n";
}
my $timed_out = 0;
$SIG{ALRM} = sub {
    $timed_out = 1;
    kill 'TERM', -$pid;
    sleep 3;
    kill 'KILL', -$pid;
};
alarm $secs;
my $got;
do { $got = waitpid($pid, 0); } while ($got == -1 && $! == 4 && !$timed_out);
waitpid($pid, 0) if $timed_out;
exit 124 if $timed_out;
exit($? >> 8);
