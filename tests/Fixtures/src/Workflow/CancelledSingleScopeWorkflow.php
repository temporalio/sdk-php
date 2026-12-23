<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Workflow;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowMethod;
use Temporal\Tests\Activity\SimpleActivity;

#[Workflow\WorkflowInterface]
class CancelledSingleScopeWorkflow
{
    private array $status = [];

    #[Workflow\QueryMethod(name: 'getStatus')]
    public function getStatus(): array
    {
        return $this->status;
    }

    #[WorkflowMethod(name: 'CancelledSingleScopeWorkflow')]
    public function handler(): string
    {
        $simple = Workflow::newActivityStub(
            SimpleActivity::class,
            ActivityOptions::new()
                ->withStartToCloseTimeout(5),
        );

        $this->status[] = 'start';
        try {
            Workflow::async(
                function () use ($simple): void {
                    try {
                        $this->status[] = 'in scope';
                        $simple->slow('1');
                    } catch (CanceledFailure $e) {
                        // after process is complete, do not use for business logic
                        $this->status[] = 'captured in scope';
                        throw $e;
                    }
                },
            )->onCancel(
                function (): void {
                    $this->status[] = 'on cancel';
                },
            )->await();
        } catch (CanceledFailure $e) {
            $this->status[] = 'captured in process';
        }

        return 'OK';
    }
}
