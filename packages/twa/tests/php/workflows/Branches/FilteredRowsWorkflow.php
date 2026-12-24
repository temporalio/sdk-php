<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FilteredRowsWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $rows = array_filter(yield $shop->rows(), fn(array $row) => $row['paid']);
        if ($rows) {
            yield $shop->refund();
        } else {
            yield $shop->ship();
        }
    }
}
