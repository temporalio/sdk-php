<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChangedArgumentInBranchWorkflow
{
    #[WorkflowMethod('ChangedArgumentInBranch')]
    public function run()
    {
        $i = 1;
        $match = [match ($this->id($i++)) {
            $this->id($i++) => $this->id($i++),
            1 => $this->id($i += 10),
            default => $this->id($i += 100),
        }, $i];
        $coalesce = [$this->id(null) ?? $this->id($i++), $i, $this->id($i) ?? $this->id($i++), $i];
        $and = [$this->isPositive($i++) && $this->isPositive($i++), $this->isPositive(-1) && $this->isPositive($i++), $i];
        $or = [$this->isPositive($i++) || $this->isPositive($i++), $this->isPositive(-1) || $this->isPositive($i++), $i];
        $ternary = [$this->isPositive($i++) ? $this->id($i++) : $this->id($i += 100), $i];

        return [$match, $coalesce, $and, $or, $ternary];
    }

    private function id(?int $value): ?int
    {
        return $value;
    }

    private function isPositive(int $value): bool
    {
        return $value > 0;
    }
}
