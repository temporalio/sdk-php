<?php

declare(strict_types=1);

namespace App\Real;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ImportedRowsWorkflow
{
    #[WorkflowMethod]
    public function run(int $total, int $size)
    {
        for ($offset = 0; $offset < $total; $offset += $size) {
            yield Shop::activities()->report("row {$offset}");
        }
    }
}
