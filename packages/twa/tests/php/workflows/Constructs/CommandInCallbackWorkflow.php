<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CommandInCallbackWorkflow
{
    #[WorkflowMethod('CommandInCallback')]
    public function run()
    {
        $scope = Workflow::async(static function () {
            $value = 1;

            return yield Workflow::executeActivity('a', [$value], ActivityOptions::new()->withStartToCloseTimeout(5), 'int')
                ->then(static fn(int $value) => Workflow::executeActivity('b', [$value], ActivityOptions::new()->withStartToCloseTimeout(5), 'int'))
                ->catch(static function (\Throwable $error) {
                    Workflow::executeActivity('c', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int');

                    return 0;
                });
        });
        yield Workflow::timer(1);
        $scope->cancel();
        yield Workflow::timer(2);

        return 'done';
    }
}
