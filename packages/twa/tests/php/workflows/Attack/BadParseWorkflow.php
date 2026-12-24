<?php

declare(strict_types=1);

namespace App\Attack;

use App\Branches\Shop;
use Carbon\CarbonImmutable;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class BadParseWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $day = CarbonImmutable::parse(yield $shop->order());

        return $day->format('Y');
    }
}
