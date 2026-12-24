<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PaidRowsWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $rows = [yield $shop->rows(), yield $shop->rows()];

        $paid = array_filter($rows, static function (array $row) {
            return $row['paid'];
        });

        return count($paid);
    }
}
