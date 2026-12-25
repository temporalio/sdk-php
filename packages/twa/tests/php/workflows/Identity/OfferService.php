<?php

declare(strict_types=1);

namespace App\Identity;

use Temporal\Nexus\Attribute\Operation;
use Temporal\Nexus\Attribute\Service;

#[Service]
interface OfferService
{
    #[Operation]
    public function offer(string $account): Offer;
}
