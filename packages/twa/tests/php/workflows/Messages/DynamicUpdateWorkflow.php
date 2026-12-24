<?php

declare(strict_types=1);

namespace App\Messages;

use Temporal\DataConverter\ValuesInterface;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DynamicUpdateWorkflow
{
    private int $total = 0;

    #[WorkflowMethod('DynamicUpdate')]
    public function run()
    {
        Workflow::registerDynamicUpdate($this->change(...), function (string $name, ValuesInterface $values): void {
            if ($name === 'other') {
                throw new \InvalidArgumentException('unknown name');
            }
        });
        Workflow::registerUpdate('clear', fn() => $this->total = 0);
        yield Workflow::await(fn() => $this->total > 0);

        return $this->total;
    }

    private function change(string $name, ValuesInterface $values): string
    {
        $this->total += $values->getValue(0);

        return $name;
    }
}
