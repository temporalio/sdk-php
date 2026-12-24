<?php

declare(strict_types=1);

namespace App\Constructs;

use React\Promise\PromiseInterface;
use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ForeignCallbackWorkflow
{
    private ?PromiseInterface $step = null;

    #[WorkflowMethod('ForeignCallback')]
    public function run()
    {
        $scope = Workflow::async(function () {
            $this->step = Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int');
            yield Workflow::timer(9);
        });
        yield Workflow::timer(1);
        $second = $this->step->then(static fn(int $value) => Workflow::executeActivity('b', [$value], ActivityOptions::new()->withStartToCloseTimeout(5), 'int'));
        yield Workflow::timer(2);
        $scope->cancel();

        return yield $second;
    }
}
