<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReferenceCaptureWorkflow
{
    #[WorkflowMethod('ReferenceCapture')]
    public function run()
    {
        $r = [];
        $x = 1;
        $f = fn(): int => $this->take($x);
        $r[] = $f();
        $r[] = $x;
        $g = function () use ($x): int {
            return $this->take($x);
        };
        $r[] = $g();
        $r[] = $x;
        $h = function () use (&$x): int {
            return $this->take($x);
        };
        $r[] = $h();
        $r[] = $x;
        $this->two($x, $x);
        $r[] = $x;
        $z = ['a' => ['b' => 1]];
        $this->change($z);
        $r[] = $z;
        yield Workflow::timer(1);

        return $r;
    }

    private function take(int &$value): int
    {
        return ++$value;
    }

    private function two(int &$left, int &$right): void
    {
        $left += 5;
        $right *= 2;
    }

    private function change(array &$list): void
    {
        $list['c'] = ['b' => \count($list)];
        $list['a'] = ['b' => 4];
        $list['d'] = ['b' => 5];
    }
}
