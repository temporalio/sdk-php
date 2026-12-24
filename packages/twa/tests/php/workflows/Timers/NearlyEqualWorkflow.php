<?php

declare(strict_types=1);

namespace App\Timers;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NearlyEqualWorkflow
{
    private string $first = '';

    #[WorkflowMethod('NearlyEqual')]
    public function run()
    {
        $one = Workflow::async(function () {
            yield Workflow::timer('5999 milliseconds');
            $this->first = $this->first ?: 'a';
        });
        $two = Workflow::async(function () {
            yield Workflow::timer(5);
            $this->first = $this->first ?: 'b';
        });
        yield $one;
        yield $two;

        return $this->first;
    }
}
