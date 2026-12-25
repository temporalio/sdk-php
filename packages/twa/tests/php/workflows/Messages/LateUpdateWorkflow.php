<?php

declare(strict_types=1);

namespace App\Messages;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LateUpdateWorkflow
{
    private int $total = 0;

    #[Workflow\UpdateMethod('clear')]
    public function clear(): void
    {
        $this->total = 0;
    }

    #[WorkflowMethod('LateUpdate')]
    public function run()
    {
        yield Workflow::timer(1);
        Workflow::registerUpdate(
            'set',
            function (int $value) {
                yield Workflow::timer(1);

                return $this->total = $value;
            },
            function (int $value): void {
                if ($value > 5) {
                    throw new \InvalidArgumentException('large');
                }
            },
        );
        yield Workflow::await(fn() => $this->total > 0);

        return $this->total;
    }
}
