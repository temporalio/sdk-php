<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\UpdateMethod;
use Temporal\Workflow\UpdateValidatorMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReferenceValidatorWorkflow
{
    private int $total = 0;

    #[WorkflowMethod('ReferenceValidator')]
    public function run()
    {
        yield Workflow::await(fn(): bool => $this->total > 0);

        return $this->total;
    }

    #[UpdateMethod('add')]
    public function add(array $values): int
    {
        $this->total = \count($values);

        return $this->total;
    }

    #[UpdateValidatorMethod(forUpdate: 'add')]
    public function check(array $values): void
    {
        $sum = 0;
        \array_map(static function (int $value) use (&$sum): void {
            $sum += $value;
        }, $values);
        if ($sum === 0) {
            throw new \InvalidArgumentException('empty');
        }
    }
}
