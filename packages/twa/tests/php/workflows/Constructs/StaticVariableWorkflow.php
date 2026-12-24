<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StaticVariableWorkflow
{
    #[WorkflowMethod('StaticVariable')]
    public function run()
    {
                static $count = 0, $names = [];
                static $last;
                $count++;
                $names['a'] = $count;
                $last = 'z';
                yield Workflow::timer(1);
                $read = function () use ($count) {
                    return $count;
                };
                $short = fn (int $last) => $last;

                return [$count, $read(), $short(4), $this->plain()];
    }

    private function plain(): int
    {
        $count = 7;

        return $count;
    }
}
