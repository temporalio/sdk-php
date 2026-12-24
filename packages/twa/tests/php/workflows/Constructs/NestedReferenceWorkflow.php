<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NestedReferenceWorkflow
{
    #[WorkflowMethod('NestedReference')]
    public function run()
    {
        $value = 1;
        $outer = function () use (&$value): \Generator {
            $inner = static function () use (&$value): void {
                $value *= 3;
            };
            yield Workflow::timer(1);
            $inner();
            $value++;
        };
        $copy = $value;
        yield Workflow::async($outer);
        yield Workflow::async($outer);

        return [$value, $copy];
    }
}
