<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RandomSources
{
    #[WorkflowMethod]
    public function run()
    {
        password_hash('secret', PASSWORD_DEFAULT);
        \Illuminate\Support\Str::uuid();
        \Symfony\Component\Uid\Ulid::generate();
        sodium_crypto_secretbox_keygen();
        \Symfony\Component\Uid\Uuid::v7();
        new \Symfony\Component\Uid\UuidV4();
        openssl_pkey_new();
        sodium_crypto_sign_seed_keypair($seed);
        \Ramsey\Uuid\Uuid::uuid5($namespace, 'name');
        Str::uuid();
    }
}

final class Str
{
    public static function uuid(): string
    {
        return 'fixed';
    }
}
