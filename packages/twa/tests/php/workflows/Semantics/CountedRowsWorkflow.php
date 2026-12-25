<?php

declare(strict_types=1);

namespace App\Semantics;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CountedRowsWorkflow
{
    private int $count = 0;

    #[WorkflowMethod]
    public function run()
    {
        $rows = yield Shop::activities()->order();
        array_map(function ($row) {
            $this->count++;
        }, $rows);
        yield Shop::activities()->ship();
    }
}
