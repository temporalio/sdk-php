<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Activity\ActivityOptions;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CallbackWorkflow
{
    private int $sum = 0;
    private int $ended = 0;

    #[WorkflowMethod('Callback')]
    public function run()
    {
        $options = ActivityOptions::new()->withStartToCloseTimeout(5);
        $steps = [];
        foreach ([1, 2] as $number) {
            $steps[] = Workflow::executeActivity('a', [$number], $options, 'int')
                ->then(function (int $result) {
                    $this->sum += $result;

                    return $result;
                })
                ->finally(function () {
                    $this->ended++;
                });
        }
        $values = yield Promise::all($steps);

        return [$values, $this->sum, $this->ended];
    }
}
