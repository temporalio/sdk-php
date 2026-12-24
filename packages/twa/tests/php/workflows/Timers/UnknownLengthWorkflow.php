<?php

declare(strict_types=1);

namespace App\Timers;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownLengthWorkflow
{
    private string $first = '';

    #[WorkflowMethod('UnknownLength')]
    public function run()
    {
        $one = Workflow::async(function () {
            yield Workflow::timer((int) Workflow::getInfo()->attempt);
            $this->first = $this->first ?: 'a';
        });
        $two = Workflow::async(function () {
            yield Workflow::timer(10);
            $this->first = $this->first ?: 'b';
        });
        yield $one;
        yield $two;

        return $this->first;
    }
}
